//! `primitive`: box / cylinder / sphere / cone / torus, optionally positioned.

use super::refs::PlaneOut;
use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::command::Primitive;
use crate::protocol::{CmdError, CmdResult};
use cad_core::Plane;
use cad_model::feature::{FeatureKind, PlaneDef, PlaneFeature, PrimitiveFeature, PrimitiveShape};
use cad_model::{Expr, FeatureId, PlaneRef};
use serde_json::Value;

impl Ctx<'_> {
    fn req(&self, q: &Option<Qty>, name: &str, shape: &str) -> CmdResult<Expr> {
        let q = q.as_ref().ok_or_else(|| CmdError::bad(format!("{shape} needs \"{name}\"")))?;
        if self.eval_length(q)? <= 0.0 {
            return Err(CmdError::invalid(format!("{name} must be positive")));
        }
        Ok(Expr::new(q.expr()))
    }

    pub fn primitive(&mut self, a: Primitive) -> CmdResult<Value> {
        let s = a.shape.trim().to_ascii_lowercase();
        let shape = match s.as_str() {
            "box" | "cube" | "block" => {
                let [x, y, z] = a.size.clone().ok_or_else(|| CmdError::bad("box needs \"size\": [x, y, z] (centred in X/Y, from the plane up)"))?;
                PrimitiveShape::Box { x: self.req(&Some(x), "size[0]", "box")?, y: self.req(&Some(y), "size[1]", "box")?, z: self.req(&Some(z), "size[2]", "box")? }
            }
            "cylinder" => PrimitiveShape::Cylinder { radius: self.req(&a.radius, "radius", "cylinder")?, height: self.req(&a.height, "height", "cylinder")? },
            "sphere" => PrimitiveShape::Sphere { radius: self.req(&a.radius, "radius", "sphere")? },
            "cone" => {
                let r2 = a.r2.as_ref().map(|q| Expr::new(q.expr())).unwrap_or_else(|| Expr::new("0 mm"));
                PrimitiveShape::Cone { r1: self.req(&a.r1, "r1", "cone")?, r2, height: self.req(&a.height, "height", "cone")? }
            }
            "torus" => PrimitiveShape::Torus { major: self.req(&a.major, "major", "torus")?, minor: self.req(&a.minor, "minor", "torus")? },
            _ => return Err(CmdError::bad(format!("unknown shape \"{}\"", a.shape)).with_hint("use box, cylinder, sphere, cone or torus")),
        };
        let op = self.body_op(a.op.as_deref(), a.targets.as_ref(), self.default_op())?;
        let base = match self.plane_spec(a.plane.as_ref())? {
            PlaneOut::Ref(p) => p,
            PlaneOut::NewPlane(_) => return Err(CmdError::bad("use \"position\" to place a primitive; offset planes are not supported here")),
        };
        let id = match a.position {
            None => self.add_checked(FeatureKind::Primitive(PrimitiveFeature { shape, plane: base, op }), a.name, a.keep_on_error)?,
            Some(pos) => {
                let frame = match base {
                    PlaneRef::Top => Plane::XY,
                    PlaneRef::Front => Plane::XZ,
                    PlaneRef::Right => Plane::YZ,
                    _ => return Err(CmdError::bad("\"position\" works with the Top/Front/Right planes only")),
                };
                let o = self.p3_mm(pos);
                let pts = [o.to_array(), (o + frame.x_dir).to_array(), (o + frame.y_dir).to_array()];
                let pid = FeatureId(self.session.doc.next_id);
                let plane = FeatureKind::Plane(PlaneFeature { def: PlaneDef::ThreePoints { points: pts }, flip: false });
                let prim = FeatureKind::Primitive(PrimitiveFeature { shape, plane: PlaneRef::Feature(pid), op });
                self.add_many_checked(vec![(plane, None), (prim, a.name)], a.keep_on_error)?[1]
            }
        };
        self.feature_result(id)
    }
}
