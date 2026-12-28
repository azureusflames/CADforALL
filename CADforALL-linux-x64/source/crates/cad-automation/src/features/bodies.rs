//! Body-level convenience features: shell, pattern, mirror, boolean.

use crate::engine::Ctx;
use crate::protocol::command::{Boolean, Mirror, Pattern, Shell};
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{BooleanFeature, CircularPatternFeature, FeatureKind, LinearPatternFeature, MirrorFeature, OpKind, ShellFeature};
use cad_model::Expr;
use serde_json::Value;

impl Ctx<'_> {
    pub fn shell(&mut self, a: Shell) -> CmdResult<Value> {
        let faces = match &a.faces {
            Some(sel) => self.select_faces(sel)?,
            None => Vec::new(),
        };
        let body = match &a.body {
            Some(b) => Some(self.body_id(b)?),
            None if faces.is_empty() => {
                let all = self.bodies_or_all(None)?;
                if all.len() > 1 {
                    return Err(CmdError::invalid("several bodies exist: pass \"body\" or \"faces\" to remove"));
                }
                Some(all[0])
            }
            None => None,
        };
        if self.eval_length(&a.thickness)? <= 0.0 {
            return Err(CmdError::invalid("shell thickness must be positive"));
        }
        let def = ShellFeature { faces, body, thickness: a.thickness.to_expr(), outward: a.outward };
        let id = self.add_checked(FeatureKind::Shell(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }

    pub fn pattern(&mut self, a: Pattern) -> CmdResult<Value> {
        let bodies = self.bodies_or_all(a.bodies.as_ref())?;
        let n = self.eval_count(&a.count)?;
        if n < 2 {
            return Err(CmdError::invalid("count must be at least 2 (it includes the original)"));
        }
        let count = a.count.to_expr();
        let kind = match a.kind.trim().to_ascii_lowercase().as_str() {
            "linear" => {
                let dir = a.direction.as_ref().ok_or_else(|| CmdError::bad("linear pattern needs \"direction\" (e.g. \"X\" or an edge)"))?;
                let (direction, neg) = self.axis_spec_signed(dir, None)?;
                let spacing = a.spacing.as_ref().ok_or_else(|| CmdError::bad("linear pattern needs \"spacing\""))?;
                self.eval_length(spacing)?;
                let second = match &a.second_direction {
                    Some(d2) => {
                        let (ax, neg2) = self.axis_spec_signed(d2, None)?;
                        let c2 = a.second_count.as_ref().ok_or_else(|| CmdError::bad("second_direction needs second_count"))?;
                        let s2 = a.second_spacing.as_ref().ok_or_else(|| CmdError::bad("second_direction needs second_spacing"))?;
                        self.eval_count(c2)?;
                        self.eval_length(s2)?;
                        let s2_expr = if neg2 { format!("-({})", s2.expr()) } else { s2.expr() };
                        Some((ax, c2.to_expr(), Expr::new(s2_expr)))
                    }
                    None => None,
                };
                FeatureKind::LinearPattern(LinearPatternFeature { bodies, direction, count, spacing: spacing.to_expr(), flip: a.reverse ^ neg, second, merge: a.merge })
            }
            "circular" => {
                let ax = a.axis.as_ref().ok_or_else(|| CmdError::bad("circular pattern needs \"axis\" (e.g. \"Z\")"))?;
                let (axis, neg) = self.axis_spec_signed(ax, None)?;
                let angle = a.angle.as_ref().map(|q| q.expr()).unwrap_or_else(|| "360 deg".into());
                self.eval_angle(&angle.as_str().into())?;
                FeatureKind::CircularPattern(CircularPatternFeature { bodies, axis, count, angle: Expr::new(angle), flip: a.reverse ^ neg, merge: a.merge })
            }
            other => return Err(CmdError::bad(format!("unknown pattern type \"{other}\"")).with_hint("use \"linear\" or \"circular\"")),
        };
        let id = self.add_checked(kind, a.name, a.keep_on_error)?;
        self.feature_result(id)
    }

    pub fn mirror(&mut self, a: Mirror) -> CmdResult<Value> {
        let bodies = self.bodies_or_all(a.bodies.as_ref())?;
        let plane = self.plane_ref(&a.plane)?;
        let id = self.add_checked(FeatureKind::Mirror(MirrorFeature { bodies, plane, merge: a.merge }), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }

    pub fn boolean(&mut self, a: Boolean) -> CmdResult<Value> {
        let op = self.body_op(Some(&a.op), None, OpKind::Add)?.kind;
        if op == OpKind::New {
            return Err(CmdError::bad("boolean op must be add, remove or intersect"));
        }
        let targets = a.targets.iter().map(|b| self.body_id(b)).collect::<CmdResult<Vec<_>>>()?;
        let tools = a.tools.iter().map(|b| self.body_id(b)).collect::<CmdResult<Vec<_>>>()?;
        if targets.is_empty() || tools.is_empty() {
            return Err(CmdError::bad("boolean needs at least one target and one tool body"));
        }
        let def = BooleanFeature { op, targets, tools, keep_tools: a.keep_tools };
        let id = self.add_checked(FeatureKind::Boolean(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }
}
