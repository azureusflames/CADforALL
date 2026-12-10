//! `revolve`: sketch regions around an axis.

use crate::engine::Ctx;
use crate::protocol::command::Revolve;
use crate::protocol::CmdResult;
use cad_model::feature::{FeatureKind, RevolveExtent, RevolveFeature};
use cad_model::Expr;
use serde_json::Value;

impl Ctx<'_> {
    pub fn revolve(&mut self, a: Revolve) -> CmdResult<Value> {
        let sk = self.sketch_id(a.sketch.as_ref())?;
        let regions = self.region_refs(sk, a.regions.as_ref())?;
        let axis = self.axis_spec(&a.axis, Some(sk))?;
        let extent = match &a.angle {
            None => RevolveExtent::Full,
            Some(q) => {
                let v = self.eval_angle(q)?;
                if v.abs() >= std::f64::consts::TAU - 1e-9 {
                    RevolveExtent::Full
                } else if a.symmetric {
                    RevolveExtent::Symmetric(Expr::new(q.expr()))
                } else {
                    RevolveExtent::OneSide(Expr::new(q.expr()))
                }
            }
        };
        let op = self.body_op(a.op.as_deref(), a.targets.as_ref(), self.default_op())?;
        let def = RevolveFeature { regions, axis, extent, flip: a.reverse, op };
        let id = self.add_checked(FeatureKind::Revolve(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }
}
