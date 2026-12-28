//! Convenience feature commands that take friendly parameters and pick
//! sensible defaults, then add an ordinary cad_model feature (one undo step).

mod bodies;
mod edges;
mod extrude;
mod face_edit;
mod gear;
mod hole;
mod parts;
mod primitive;
pub mod refs;
mod revolve;
mod thread;

use crate::engine::Ctx;
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::ThreadMode;
use cad_model::FeatureId;
use serde_json::{json, Value};

pub(crate) fn parse_thread_mode(s: Option<&str>, default: ThreadMode, field: &str) -> CmdResult<ThreadMode> {
    match s.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None => Ok(default),
        Some("cosmetic") => Ok(ThreadMode::Cosmetic),
        Some("modeled" | "modelled") => Ok(ThreadMode::Modeled),
        Some(other) => Err(CmdError::bad(format!("unknown {field} \"{other}\"")).with_hint("cosmetic or modeled")),
    }
}

impl Ctx<'_> {
    /// Feature summary plus the resulting bodies (volume / bbox) for quick feedback.
    pub fn feature_result(&self, id: FeatureId) -> CmdResult<Value> {
        let mut v = self.feature_summary(self.feature(id)?);
        let names = self.body_names();
        let bodies: Vec<Value> = self
            .state()
            .bodies
            .iter()
            .zip(names)
            .map(|(b, (_, n))| {
                let bb = b.solid.bbox();
                json!({"id": b.id.0, "name": n, "volume": self.vol(cad_kernel::mass_properties(&b.solid, 1.0).volume),
                       "bbox": {"min": self.pt(bb.min), "max": self.pt(bb.max)}})
            })
            .collect();
        v["bodies"] = json!(bodies);
        Ok(v)
    }
}
