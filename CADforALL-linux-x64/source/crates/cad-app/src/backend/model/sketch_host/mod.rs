//! Sketch mode: hosts the interactive [`SketchEditor`] for a new or existing
//! sketch feature. Edits are applied to the live document without undo
//! steps; Finish commits the whole sketch session as one undo step.

mod external;
pub mod input;

use super::live::LiveEdit;
use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent, SolverStatus, UiCtx, ViewportPointer};
use crate::commands::Notification;
use crate::input::Action;
use crate::sketch_mode::{SketchEditor, SketchEvent};
use cad_model::feature::SketchFeature;
use cad_model::{FeatureId, FeatureKind, PlaneRef};

pub struct SketchSession {
    pub live: LiveEdit,
    pub editor: SketchEditor,
    pub plane_ref: PlaneRef,
    pub pointer: input::PointerTracker,
    /// Events produced outside a command context (properties panel).
    pub pending: Vec<SketchEvent>,
}

impl SketchSession {
    pub fn feature(&self) -> FeatureId {
        self.live.feature
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Sketch(SketchFeature { plane: self.plane_ref, sketch: self.editor.sketch().clone() })
    }
}

impl ModelBackend {
    /// Insert a new sketch on `plane` and open the editor.
    pub(crate) fn start_new_sketch(&mut self, plane: PlaneRef, ctx: &mut BackendCtx) {
        if self.editing_live() {
            return;
        }
        let kind = FeatureKind::Sketch(SketchFeature { plane, sketch: cad_sketch::Sketch::default() });
        let Some(live) = LiveEdit::begin_new(&mut self.session, self.studio, kind.clone()) else { return };
        live.update(&mut self.session, Some(kind));
        self.open_editor(live, plane, cad_sketch::Sketch::default(), ctx);
    }

    /// Open the editor on an existing sketch feature.
    pub(crate) fn start_edit_sketch(&mut self, f: FeatureId, ctx: &mut BackendCtx) {
        let Some(FeatureKind::Sketch(sk)) = self.session.doc.studio(self.studio).and_then(|s| s.feature(f)).map(|x| x.kind.clone()) else { return };
        let Some(live) = LiveEdit::begin_edit(&mut self.session, self.studio, f) else { return };
        live.update(&mut self.session, Some(FeatureKind::Sketch(sk.clone())));
        self.open_editor(live, sk.plane, sk.sketch, ctx);
    }

    fn open_editor(&mut self, live: LiveEdit, plane_ref: PlaneRef, sketch: cad_sketch::Sketch, ctx: &mut BackendCtx) {
        let plane = self.session.result(self.studio).and_then(|r| r.sketches.get(&live.feature)).map(|s| s.plane);
        let Some(plane) = plane else {
            let err = live.error(&self.session).unwrap_or_else(|| "the sketch plane could not be resolved".into());
            live.cancel(&mut self.session);
            ctx.notify(Notification::error(format!("Cannot sketch here: {err}")));
            return;
        };
        let mut editor = SketchEditor::new(sketch, plane, ctx.units);
        editor.set_overlay_id(live.feature.0);
        editor.set_variables((*self.variables_snapshot()).clone());
        editor.set_external_geometry(external::projected_edges(&live.base, &plane, &self.cache));
        ctx.events.push(BackendEvent::LookAt { normal: plane.normal, up: plane.y_dir });
        ctx.events.push(BackendEvent::SetSelection(Vec::new()));
        self.solver = SolverStatus::Text(editor.status().to_owned());
        let pending = editor.take_events();
        self.sketch = Some(SketchSession { live, editor, plane_ref, pointer: Default::default(), pending });
        self.sync.force = true;
    }

    /// Route an action to the editor. Returns true when handled (always while sketching).
    pub(crate) fn sketch_action(&mut self, a: Action, ctx: &mut BackendCtx) -> bool {
        let Some(s) = self.sketch.as_mut() else { return false };
        let handled = s.editor.handle_action(a);
        let mut ev = std::mem::take(&mut s.pending);
        ev.extend(s.editor.take_events());
        if !handled && a.category() == "Features" {
            ctx.notify(Notification::info("Finish the sketch first"));
        }
        self.sketch_events(ev, ctx);
        true
    }

    /// Viewport pointer → editor. Returns true while in sketch mode.
    pub(crate) fn sketch_viewport(&mut self, p: &ViewportPointer, ctx: &mut BackendCtx) -> bool {
        let Some(s) = self.sketch.as_mut() else { return false };
        let vi = s.pointer.input(p, s.editor.plane(), s.feature().0, s.editor.wants_keyboard());
        let mut ev = std::mem::take(&mut s.pending);
        ev.extend(s.editor.handle_viewport(&vi));
        self.sketch_events(ev, ctx);
        self.push_sketch_overlay();
        true
    }

    fn sketch_events(&mut self, ev: Vec<SketchEvent>, ctx: &mut BackendCtx) {
        for e in ev {
            let Some(s) = self.sketch.as_mut() else { return };
            match e {
                SketchEvent::Changed => {
                    // live document update without regenerating (cheap while dragging)
                    let kind = s.kind();
                    if let Some(f) = self.session.doc.studio_mut(self.studio).and_then(|st| st.feature_mut(s.live.feature)) {
                        f.kind = kind;
                    }
                }
                SketchEvent::Status(t) => self.solver = SolverStatus::Text(t),
                SketchEvent::Finished => self.finish_sketch(true, ctx),
                SketchEvent::Cancelled => self.finish_sketch(false, ctx),
                SketchEvent::RequestDimensionEdit { .. } => {}
            }
        }
    }

    /// Leave sketch mode, committing (one undo step) or discarding.
    pub(crate) fn finish_sketch(&mut self, commit: bool, _ctx: &mut BackendCtx) {
        let Some(s) = self.sketch.take() else { return };
        if commit {
            let kind = s.kind();
            s.live.commit(&mut self.session, kind);
        } else {
            s.live.cancel(&mut self.session);
        }
        self.solver = SolverStatus::Idle;
        self.sync.force = true;
    }

    /// Replace the edited sketch's overlay with the editor's (drawn on top).
    pub(crate) fn push_sketch_overlay(&mut self) {
        let Some(s) = &self.sketch else { return };
        let id = s.feature().0;
        self.scene.sketches.retain(|o| o.id != id);
        let mut o = s.editor.overlay();
        o.id = id;
        o.active = true;
        o.visible = true;
        self.scene.sketches.push(o);
    }

    /// Properties pane while sketching: the editor's panel.
    pub(crate) fn sketch_panel(&mut self, ui: &mut egui::Ui, _ctx: &mut UiCtx) -> bool {
        let Some(s) = self.sketch.as_mut() else { return false };
        let ev = s.editor.ui_panel(ui);
        s.pending.extend(ev);
        true
    }

    pub(crate) fn sketch_wants_keyboard(&self) -> bool {
        self.sketch.as_ref().is_some_and(|s| s.editor.wants_keyboard())
    }
}
