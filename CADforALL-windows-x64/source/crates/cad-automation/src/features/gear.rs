//! `gear`: any gear type from friendly parameters; the response adds the
//! derived diameters so an agent can place a mating gear.

use super::refs::PlaneOut;
use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::command::Gear;
use crate::protocol::{CmdError, CmdResult};
use cad_mech::{GearDims, GearType, Hand};
use cad_model::feature::{FeatureKind, GearFeature, GearHub, GearSize, KeyOverride, SplineDef, SplineKind, TipReliefDef};
use cad_model::regen::features::gear::gear_spec;
use cad_model::regen::Evaluator;
use cad_model::Expr;
use serde_json::{json, Value};

pub fn parse_hand(s: Option<&str>) -> CmdResult<Hand> {
    match s.map(|s| s.trim().to_ascii_lowercase()) {
        None => Ok(Hand::Right),
        Some(s) if s == "right" || s == "r" || s == "rh" => Ok(Hand::Right),
        Some(s) if s == "left" || s == "l" || s == "lh" => Ok(Hand::Left),
        Some(s) => Err(CmdError::bad(format!("unknown hand \"{s}\"")).with_hint("use \"right\" or \"left\"")),
    }
}

impl Ctx<'_> {
    /// Build the GearFeature definition from the command (no document change).
    pub fn gear_definition(&self, a: &Gear) -> CmdResult<GearFeature> {
        let mut g = GearFeature::default();
        if let Some(t) = &a.gear_type {
            g.gear_type = GearType::from_keyword(t).ok_or_else(|| {
                CmdError::bad(format!("unknown gear type \"{t}\"")).with_hint("spur, helical, herringbone, internal, rack, bevel, worm, worm_wheel")
            })?;
            if g.gear_type == GearType::Worm {
                g.face_width = Expr::new("30 mm");
            }
        }
        let set = |dst: &mut Expr, q: &Option<Qty>| {
            if let Some(q) = q {
                *dst = q.to_expr();
            }
        };
        set(&mut g.teeth, &a.teeth);
        match (&a.module, &a.diametral_pitch) {
            (Some(_), Some(_)) => return Err(CmdError::bad("give either module or diametral_pitch, not both")),
            (Some(m), None) => g.size = GearSize::Module(m.to_expr()),
            (None, Some(p)) => g.size = GearSize::DiametralPitch(p.to_expr()),
            (None, None) => {}
        }
        set(&mut g.pressure_angle, &a.pressure_angle);
        set(&mut g.helix_angle, &a.helix_angle);
        g.hand = parse_hand(a.hand.as_deref())?;
        set(&mut g.profile_shift, &a.profile_shift);
        set(&mut g.addendum, &a.addendum);
        set(&mut g.dedendum, &a.dedendum);
        set(&mut g.root_fillet, &a.root_fillet);
        set(&mut g.backlash, &a.backlash);
        set(&mut g.face_width, &a.face_width);
        set(&mut g.bore, &a.bore);
        if let Some(k) = a.keyed {
            g.keyed = k;
        }
        if a.key_width.is_some() || a.key_depth.is_some() {
            let (w, d) = (a.key_width.as_ref(), a.key_depth.as_ref());
            let (Some(w), Some(d)) = (w, d) else { return Err(CmdError::bad("give both key_width and key_depth (or neither for DIN 6885)")) };
            g.key = Some(KeyOverride { width: w.to_expr(), depth: d.to_expr() });
            g.keyed = true;
        }
        g.flat = a.flat.as_ref().map(Qty::to_expr);
        match (&a.hub_diameter, &a.hub_length) {
            (Some(d), Some(l)) => g.hub = Some(GearHub { diameter: d.to_expr(), length: l.to_expr() }),
            (None, None) => {}
            _ => return Err(CmdError::bad("give both hub_diameter and hub_length")),
        }
        set(&mut g.rim_diameter, &a.rim_diameter);
        set(&mut g.rack_height, &a.rack_height);
        set(&mut g.mate_teeth, &a.mate_teeth);
        set(&mut g.starts, &a.starts);
        set(&mut g.worm_diameter, &a.worm_diameter);
        set(&mut g.spiral_angle, &a.spiral_angle);
        if let Some(amount) = &a.tip_relief {
            let parabolic = match a.tip_relief_type.as_deref().map(|s| s.trim().to_ascii_lowercase()) {
                None => false,
                Some(s) if s == "linear" => false,
                Some(s) if s == "parabolic" => true,
                Some(s) => return Err(CmdError::bad(format!("unknown tip_relief_type \"{s}\"")).with_hint("linear or parabolic")),
            };
            g.tip_relief = Some(TipReliefDef { amount: amount.to_expr(), start_diameter: Qty::opt_expr(&a.tip_relief_start), parabolic });
        }
        if let Some(name) = &a.spline {
            let found = cad_mech::gear::spline::find_spline(name).ok_or_else(|| {
                CmdError::invalid(format!("unknown spline \"{name}\"")).with_hint("ISO 14 like \"6x23x26\" or DIN 5480 like \"W25x1.25x18\"; custom sizes via add_feature (Gear.spline)")
            })?;
            let kind = if matches!(found, cad_mech::SplineBore::Involute { .. }) { SplineKind::Involute } else { SplineKind::Straight };
            g.spline = Some(SplineDef { kind, size: name.clone(), ..SplineDef::default() });
        }
        g.plane = match self.plane_spec(a.plane.as_ref())? {
            PlaneOut::Ref(p) => p,
            PlaneOut::NewPlane(_) => return Err(CmdError::bad("use \"offset\" with Top/Front/Right or a face; offset planes are not supported here")),
        };
        if let Some([x, y]) = &a.position {
            g.position = [x.to_expr(), y.to_expr()];
        }
        set(&mut g.offset, &a.offset);
        set(&mut g.rotation, &a.rotation);
        g.op = self.body_op(a.op.as_deref(), a.targets.as_ref(), cad_model::feature::OpKind::New)?;
        Ok(g)
    }

    /// Derived values of a gear definition (document units).
    pub fn gear_dims_json(&self, g: &GearFeature, worm_length: Option<f64>) -> CmdResult<Value> {
        let (spec, _) = gear_spec(&Evaluator::new(&self.session.doc), g).map_err(|e| CmdError::invalid(e.to_string()))?;
        let d = GearDims::of(&spec);
        let mut v = json!({
            "type": spec.kind.keyword(),
            "teeth": spec.teeth,
            "module": self.len(spec.module),
            "pitch_diameter": self.len(d.pitch_diameter),
            "outside_diameter": self.len(d.outside_diameter),
            "root_diameter": self.len(d.root_diameter),
            "base_diameter": self.len(d.base_diameter),
            "circular_pitch": self.len(d.circular_pitch),
            "undercut": d.undercut,
        });
        if let Some(k) = spec.bore.keyway {
            v["keyway"] = json!({"width": self.len(k.width), "depth": self.len(k.depth)});
        }
        if spec.kind == GearType::WormWheel {
            let l = worm_length.unwrap_or(30.0);
            let a = cad_mech::gear::worm::worm_center_distance(&spec);
            let rot = cad_mech::build::worm_wheel::worm_phase(&spec, l) - std::f64::consts::FRAC_PI_2;
            v["mate_worm"] = json!({
                "type": "worm", "plane": "Right", "face_width": self.len(l),
                "position": [self.len(a), self.len(spec.face_width / 2.0)], "offset": self.len(-l / 2.0),
                "rotation_deg": crate::engine::r6(rot.to_degrees()),
                "note": "with this wheel at the origin on Top (same module/starts/worm_diameter/hand), a worm placed like this meshes; rotating the worm by d turns the wheel by d·starts/teeth",
            });
        }
        if spec.kind == GearType::Worm || spec.kind == GearType::WormWheel {
            v["center_distance_to_mate"] = json!(self.len(cad_mech::gear::worm::worm_center_distance(&spec)));
            v["lead_angle_deg"] = json!(crate::engine::r6(spec.worm_lead_angle().to_degrees()));
        }
        if spec.kind == GearType::Bevel {
            v["pitch_cone_angle_deg"] = json!(crate::engine::r6(d.cone_or_lead_angle.to_degrees()));
        }
        Ok(v)
    }

    pub fn gear(&mut self, a: Gear) -> CmdResult<Value> {
        let g = self.gear_definition(&a)?;
        let wl = a.worm_length.as_ref().map(|q| self.eval_length(q)).transpose()?;
        let dims = self.gear_dims_json(&g, wl)?;
        let id = self.add_checked(FeatureKind::Gear(Box::new(g)), a.name, a.keep_on_error)?;
        let mut v = self.feature_result(id)?;
        v["gear"] = dims;
        Ok(v)
    }
}
