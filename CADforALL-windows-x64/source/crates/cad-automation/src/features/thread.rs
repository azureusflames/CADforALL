//! `thread`: modeled or cosmetic thread on a cylindrical face.

use super::gear::parse_hand;
use super::parse_thread_mode;
use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::command::Thread;
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{FeatureKind, ThreadFeature, ThreadLength, ThreadMode, ThreadProfile, ThreadStandard};
use cad_model::regen::features::thread::{resolve_thread, thread_face};
use cad_model::regen::Evaluator;
use serde_json::{json, Value};

impl Ctx<'_> {
    pub fn thread(&mut self, a: Thread) -> CmdResult<Value> {
        let face = self.select_one_face(&a.face)?;
        let mut t = ThreadFeature { face: Some(face), ..ThreadFeature::default() };
        if let Some(s) = &a.standard {
            t.standard = ThreadStandard::from_keyword(s)
                .ok_or_else(|| CmdError::bad(format!("unknown standard \"{s}\"")).with_hint("metric, metric_fine, unc, unf or custom"))?;
        }
        t.size = a.size.clone().unwrap_or_default();
        if let Some(p) = &a.pitch {
            t.pitch = p.to_expr();
        }
        if let Some(p) = &a.profile {
            t.profile = match p.trim().to_ascii_lowercase().as_str() {
                "iso60" | "v" | "60" | "iso" | "metric" | "un" => ThreadProfile::Iso60,
                "trapezoidal" | "tr" => ThreadProfile::Trapezoidal,
                "acme" => ThreadProfile::Acme,
                "square" => ThreadProfile::Square,
                "custom" => ThreadProfile::Custom,
                other => return Err(CmdError::bad(format!("unknown profile \"{other}\"")).with_hint("iso60, trapezoidal, acme, square or custom")),
            };
        }
        if let Some(q) = &a.angle {
            t.angle = q.to_expr();
        }
        if let Some(q) = &a.depth {
            t.depth = q.to_expr();
        }
        t.length = match &a.length {
            None => ThreadLength::Full,
            Some(Qty::Text(s)) if s.trim().eq_ignore_ascii_case("full") => ThreadLength::Full,
            Some(q) => ThreadLength::Blind(q.to_expr()),
        };
        t.internal = a.internal;
        t.hand = parse_hand(a.hand.as_deref())?;
        if let Some(q) = &a.starts {
            t.starts = q.to_expr();
        }
        t.mode = parse_thread_mode(a.mode.as_deref(), ThreadMode::Modeled, "mode")?;
        t.flip = a.flip;
        t.chamfer = a.chamfer;
        if let Some(q) = &a.runout {
            t.runout = q.to_expr();
        }
        // Resolve now so the agent learns which size was chosen.
        let tf = thread_face(self.state(), &face).map_err(|e| CmdError::invalid(e.to_string()))?;
        let internal = t.internal.unwrap_or(tf.hole);
        let rt = resolve_thread(&Evaluator::new(&self.session.doc), &t, tf.radius, internal).map_err(|e| CmdError::invalid(e.to_string()))?;
        let id = self.add_checked(FeatureKind::Thread(t), a.name, a.keep_on_error)?;
        let mut v = self.feature_result(id)?;
        v["thread"] = json!({
            "size": rt.name,
            "pitch": self.len(rt.geometry.pitch),
            "depth": self.len(rt.geometry.depth),
            "internal": internal,
            "face_diameter": self.len(2.0 * tf.radius),
        });
        if let Some(w) = self.state().warnings.get(&id) {
            v["warning"] = json!(w);
        }
        Ok(v)
    }
}
