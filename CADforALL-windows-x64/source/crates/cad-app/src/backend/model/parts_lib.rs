//! Standard parts library window wiring: part studios get a prefilled
//! Standard part dialog (placement + live preview), assemblies an instance
//! with a mate connector (`cad_model::parts`).

use super::dialogs::{self, ConvCtx};
use super::live::{placeholder_kind, LiveEdit};
use super::ModelBackend;
use crate::backend::{BackendCtx, UiCtx};
use crate::commands::{AppCommand, DocKind, Notification};
use crate::input::Action;
use crate::parts_ui::LibraryTarget;
use cad_model::feature::StandardPartFeature;
use cad_model::{Expr, FeatureKind, ItemId};
use cad_parts::PartSpec;

/// Feature definition of a library choice (placement left at defaults).
pub fn feature_of(spec: &PartSpec) -> StandardPartFeature {
    StandardPartFeature {
        part: spec.kind,
        size: spec.size.clone(),
        length: if spec.kind.has_length() { Expr::new(format!("{} mm", spec.length)) } else { Expr::default() },
        thread: spec.thread,
        detailed: spec.detailed,
        ..StandardPartFeature::default()
    }
}

impl ModelBackend {
    fn active_assembly_has_dialog(&self) -> bool {
        self.active_kind() == DocKind::Assembly
            && self.editors.asm_has_dialog(self.active_tab)
    }

    /// `Action::StandardPart`: open the library, or (after "Insert") start
    /// the prefilled dialog. None = not handled here.
    pub(crate) fn standard_part_action(&mut self, a: Action, ctx: &mut BackendCtx) -> Option<bool> {
        if a != Action::StandardPart || self.sketch.is_some() || self.dialog.is_some() {
            return None;
        }
        if self.active_assembly_has_dialog() {
            ctx.notify(Notification::info("Finish or cancel the current assembly dialog first"));
            return Some(true);
        }
        let kind = self.active_kind();
        if kind == DocKind::Drawing {
            return None;
        }
        if kind == DocKind::PartStudio
            && let Some(spec) = self.parts_lib.pending.take()
        {
            self.open_standard_part_dialog(&spec, ctx);
            return Some(true);
        }
        self.parts_lib.target = if kind == DocKind::Assembly { LibraryTarget::Assembly } else { LibraryTarget::PartStudio };
        self.parts_lib.open = true;
        Some(true)
    }

    fn open_standard_part_dialog(&mut self, spec: &PartSpec, ctx: &mut BackendCtx) {
        let pre = self.preselection(ctx.selection);
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let conv = ConvCtx { state: self.session.result(self.studio).unwrap_or(&self.sync.empty_state), studio, editing: None };
        let Some(s) = dialogs::spec("standard_part") else { return };
        let kind = FeatureKind::StandardPart(feature_of(spec));
        let mut built = (s.build)(Some(&kind), &pre, &conv);
        // Keep a picked plane / face from the viewport selection.
        if let Some(p) = dialogs::fields::plane(&pre) {
            built.refs.insert("plane".into(), vec![dialogs::fields::plane_sel(&p)]);
        }
        let live = LiveEdit::begin_new(&mut self.session, self.studio, placeholder_kind());
        self.start_dialog(built, live, None, ctx);
    }

    /// The library window (called from `windows`).
    pub(crate) fn parts_library_window(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        if !self.parts_lib.show(ctx) {
            return;
        }
        match self.active_kind() {
            DocKind::Assembly => {
                if self.active_assembly_has_dialog() {
                    u.queue.push(AppCommand::Notify(Notification::info("Finish or cancel the current assembly dialog first")));
                    return;
                }
                let Some(spec) = self.parts_lib.pending.take() else { return };
                let id = ItemId(self.active_tab);
                match cad_model::parts::insert_into_assembly(&mut self.session, id, &feature_of(&spec), cad_core::DMat4::IDENTITY) {
                    Ok(_) => {
                        self.reset_editor_baselines();
                        self.rebuild_tabs();
                        self.sync.force = true;
                        u.queue.push(AppCommand::Notify(Notification::info(format!("Inserted {} with a mate connector at its seating face", spec.designation()))));
                    }
                    Err(e) => u.queue.push(AppCommand::Notify(Notification::error(e))),
                }
            }
            _ => u.queue.push(AppCommand::Action(Action::StandardPart)),
        }
    }
}
