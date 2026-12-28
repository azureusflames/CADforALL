//! `fillet` and `chamfer` on edges chosen by selectors.

use crate::engine::Ctx;
use crate::protocol::command::{Chamfer, Fillet};
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{ChamferFeature, ChamferKind, FeatureKind, FilletFeature, RadiusPoint};
use serde_json::Value;

impl Ctx<'_> {
    pub fn fillet(&mut self, a: Fillet) -> CmdResult<Value> {
        let edges = self.select_edges(&a.edges)?;
        if self.eval_length(&a.radius)? <= 0.0 {
            return Err(CmdError::invalid("fillet radius must be positive"));
        }
        let mut radius_points = Vec::new();
        for p in &a.radius_points {
            if !(0.0..=1.0).contains(&p.at) || self.eval_length(&p.radius)? <= 0.0 {
                return Err(CmdError::invalid("radius_points need 0 <= at <= 1 and positive radii"));
            }
            radius_points.push(RadiusPoint { u: p.at, radius: p.radius.to_expr() });
        }
        let setback = a.setback.unwrap_or(1.0);
        if setback.is_nan() || setback < 1.0 {
            return Err(CmdError::invalid("setback must be >= 1"));
        }
        let def = FilletFeature {
            tangent_propagation: a.tangent_propagation.unwrap_or(true),
            radius_points,
            smooth: a.smooth,
            setback,
            ..FilletFeature::new(edges, a.radius.to_expr())
        };
        let id = self.add_checked(FeatureKind::Fillet(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }

    pub fn chamfer(&mut self, a: Chamfer) -> CmdResult<Value> {
        let edges = self.select_edges(&a.edges)?;
        if self.eval_length(&a.distance)? <= 0.0 {
            return Err(CmdError::invalid("chamfer distance must be positive"));
        }
        let d = a.distance.to_expr();
        let kind = match (&a.distance2, &a.angle) {
            (Some(d2), None) => {
                self.eval_length(d2)?;
                ChamferKind::TwoDistances(d, d2.to_expr())
            }
            (None, Some(an)) => {
                self.eval_angle(an)?;
                ChamferKind::DistanceAngle(d, an.to_expr())
            }
            (None, None) => ChamferKind::Equal(d),
            (Some(_), Some(_)) => return Err(CmdError::bad("give either \"distance2\" or \"angle\", not both")),
        };
        let def = ChamferFeature { edges, kind, tangent_propagation: a.tangent_propagation.unwrap_or(true) };
        let id = self.add_checked(FeatureKind::Chamfer(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }
}
