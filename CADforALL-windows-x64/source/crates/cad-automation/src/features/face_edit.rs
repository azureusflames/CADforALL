//! Direct face edits: `offset_face`, `move_face`, `delete_face`,
//! `replace_face`, `draft`.

use crate::engine::Ctx;
use crate::protocol::command::{DeleteFace, Draft, MoveFace, OffsetFace, ReplaceFace};
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{FaceEditFeature, FaceEditOp, FeatureKind};
use cad_model::{Expr, FaceRef};
use serde_json::Value;

impl Ctx<'_> {
    fn face_edit(&mut self, faces: Vec<FaceRef>, op: FaceEditOp, name: Option<String>, keep: bool) -> CmdResult<Value> {
        if faces.is_empty() {
            return Err(CmdError::invalid("no faces selected"));
        }
        if faces.iter().any(|f| f.body != faces[0].body) {
            return Err(CmdError::invalid("all faces must be on one body"));
        }
        let id = self.add_checked(FeatureKind::FaceEdit(FaceEditFeature { faces, op }), name, keep)?;
        self.feature_result(id)
    }

    pub fn offset_face(&mut self, a: OffsetFace) -> CmdResult<Value> {
        let faces = self.select_faces(&a.faces)?;
        self.eval_length(&a.distance)?;
        self.face_edit(faces, FaceEditOp::Offset { distance: Expr::new(a.distance.expr()) }, a.name, a.keep_on_error)
    }

    pub fn move_face(&mut self, a: MoveFace) -> CmdResult<Value> {
        let faces = self.select_faces(&a.faces)?;
        let translate = match &a.translate {
            Some(t) => {
                for q in t {
                    self.eval_length(q)?;
                }
                [Expr::new(t[0].expr()), Expr::new(t[1].expr()), Expr::new(t[2].expr())]
            }
            None => [Expr::new("0 mm"), Expr::new("0 mm"), Expr::new("0 mm")],
        };
        let rotate = match (&a.axis, &a.angle) {
            (Some(ax), Some(an)) => {
                self.eval_angle(an)?;
                Some((self.axis_spec(ax, None)?, Expr::new(an.expr())))
            }
            (None, None) => None,
            _ => return Err(CmdError::bad("give both \"axis\" and \"angle\" to rotate")),
        };
        if a.translate.is_none() && rotate.is_none() {
            return Err(CmdError::bad("give \"translate\" and/or \"axis\" + \"angle\""));
        }
        self.face_edit(faces, FaceEditOp::Move { translate, rotate }, a.name, a.keep_on_error)
    }

    pub fn delete_face(&mut self, a: DeleteFace) -> CmdResult<Value> {
        let faces = self.select_faces(&a.faces)?;
        self.face_edit(faces, FaceEditOp::Delete, a.name, a.keep_on_error)
    }

    pub fn replace_face(&mut self, a: ReplaceFace) -> CmdResult<Value> {
        let faces = self.select_faces(&a.faces)?;
        let target = self.select_one_face(&a.target)?;
        let offset = match &a.offset {
            Some(q) => {
                self.eval_length(q)?;
                Expr::new(q.expr())
            }
            None => Expr::new("0 mm"),
        };
        self.face_edit(faces, FaceEditOp::Replace { target, offset }, a.name, a.keep_on_error)
    }

    pub fn draft(&mut self, a: Draft) -> CmdResult<Value> {
        let faces = self.select_faces(&a.faces)?;
        let neutral = match &a.neutral {
            Some(v) => self.plane_ref(v)?,
            None => cad_model::PlaneRef::Top,
        };
        self.eval_angle(&a.angle)?;
        self.face_edit(faces, FaceEditOp::Draft { neutral, angle: Expr::new(a.angle.expr()), flip: a.flip }, a.name, a.keep_on_error)
    }
}
