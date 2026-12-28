//! The real backend: a `cad_model::Session` shown and edited through the GUI.
//!
//! Module map:
//! * [`ids`] / [`refmap`] — scene id namespaces, pick ↔ persistent reference mapping
//! * [`scene_build`] / [`tess_cache`] — RenderScene from regeneration results
//! * [`tree`] / [`tree_cmds`] — feature tree + parts list and their commands
//! * [`dialogs`] / [`dialog_flow`] / [`live`] — feature dialogs with live preview
//! * [`sketch_host`] — hosts the interactive sketch editor
//! * [`files`] / [`import_export`] / [`dxf`] — native files, autosave, import/export
//! * [`export_ui`] / [`resolution_ui`] — mesh export quality dialog + background job, model resolution window
//! * [`variables_ui`] / [`tools_ui`] — variables pane, measure + mass properties windows
//! * [`tabs`] — part studio / assembly / drawing tabs
//! * [`demo_model`] — sample parametric part (`--demo-model`)

mod actions;
pub mod demo_model;
pub mod dialog_flow;
pub mod dialogs;
pub mod dxf;
mod editors;
pub mod export_ui;
mod files;
mod frame;
mod hole_callouts;
mod hole_pick;
pub mod ids;
mod import_export;
pub mod live;
pub mod refmap;
pub mod scene_build;
pub mod sketch_host;
mod sync;
mod tabs;
pub mod tess_cache;
mod tools_ui;
mod print_ui;
mod parts_lib;
mod resolution_ui;
pub mod tree;
mod tree_cmds;
mod underlays;
mod variables_ui;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_mech;

use super::{Backend, BackendCtx, BackendPane, BackendView, DocTab, FrameCtx, SolverStatus, UiCtx, ViewportPointer};
use crate::commands::{AppCommand, Notification};
use crate::scene::RenderScene;
use crate::ui::widgets::tree::TreeItem;
use cad_model::{ItemId, Session};
use std::collections::HashSet;

pub struct ModelBackend {
    pub(crate) session: Session,
    /// Id of the active document tab (studio / assembly / drawing item id).
    pub(crate) active_tab: u64,
    /// Part studio shown in the 3D view (the last active studio).
    pub(crate) studio: ItemId,
    pub(crate) scene: RenderScene,
    pub(crate) tree: Vec<TreeItem>,
    pub(crate) parts: Vec<TreeItem>,
    pub(crate) tabs: Vec<DocTab>,
    pub(crate) rollback: usize,
    pub(crate) cache: tess_cache::TessCache,
    /// Hidden sketches / planes / axes / default planes (tree ids).
    pub(crate) hidden: HashSet<u64>,
    pub(crate) dialog: Option<dialog_flow::DialogSession>,
    pub(crate) sketch: Option<sketch_host::SketchSession>,
    pub(crate) solver: SolverStatus,
    pub(crate) tools: tools_ui::ToolWindows,
    pub(crate) vars: variables_ui::VariablesUi,
    pub(crate) files: files::FileState,
    pub(crate) sync: sync::SyncState,
    pub(crate) editors: editors::TabEditors,
    pub(crate) export_ui: export_ui::ExportUi,
    pub(crate) print: print_ui::PrintPanel,
    pub(crate) parts_lib: crate::parts_ui::PartsLibrary,
}

impl Default for ModelBackend {
    fn default() -> Self {
        Self::new(Session::default())
    }
}

impl ModelBackend {
    pub fn new(session: Session) -> Self {
        let studio = session.doc.studios.first().map(|s| s.id).unwrap_or_default();
        let mut b = ModelBackend {
            session,
            active_tab: studio.0,
            studio,
            scene: RenderScene::default(),
            tree: Vec::new(),
            parts: Vec::new(),
            tabs: Vec::new(),
            rollback: 0,
            cache: Default::default(),
            hidden: HashSet::new(),
            dialog: None,
            sketch: None,
            solver: SolverStatus::Idle,
            tools: Default::default(),
            vars: Default::default(),
            files: Default::default(),
            sync: Default::default(),
            editors: Default::default(),
            export_ui: Default::default(),
            print: Default::default(),
            parts_lib: Default::default(),
        };
        b.refresh();
        b
    }

    /// Backend with the sample parametric part.
    pub fn with_demo_model() -> Self {
        Self::new(demo_model::build())
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// A feature dialog or sketch is open (other edits are blocked).
    pub(crate) fn editing_live(&self) -> bool {
        self.dialog.is_some() || self.sketch.is_some()
    }

    fn block_if_live(&self, ctx: &mut BackendCtx) -> bool {
        if self.editing_live() {
            ctx.notify(Notification::info("Finish or cancel the current feature first"));
            return true;
        }
        false
    }

    /// Replace the whole document (new / open).
    pub(crate) fn replace_session(&mut self, s: Session, units_from_doc: bool) {
        self.export_ui.reset();
        *self = ModelBackend { files: std::mem::take(&mut self.files), ..ModelBackend::new(s) };
        self.files.units_from_doc = units_from_doc;
    }
}

impl Backend for ModelBackend {
    fn view(&self) -> BackendView<'_> {
        let (can_undo, can_redo) = if let Some(sk) = &self.sketch {
            (sk.editor.can_undo(), sk.editor.can_redo())
        } else if self.editing_live() {
            (false, false)
        } else {
            (self.session.history.can_undo(), self.session.history.can_redo())
        };
        BackendView {
            document_name: &self.session.doc.name,
            dirty: self.session.is_dirty(),
            scene: if self.active_kind() == crate::commands::DocKind::Assembly { &self.editors.asm_scene } else { &self.scene },
            tree: &self.tree,
            parts: &self.parts,
            rollback: self.rollback,
            tabs: &self.tabs,
            active_tab: self.active_tab,
            sketch_mode: self.sketch.is_some(),
            solver: self.solver.clone(),
            can_undo,
            can_redo,
        }
    }

    fn handle(&mut self, cmd: &AppCommand, ctx: &mut BackendCtx) -> bool {
        let handled = match cmd {
            AppCommand::Action(a) => self.action(*a, ctx),
            AppCommand::Tree(c) => {
                if !self.block_if_live(ctx) {
                    self.tree_cmd(c, ctx);
                }
                true
            }
            AppCommand::Dialog(c) => {
                self.dialog_cmd(c, ctx);
                true
            }
            AppCommand::Document(c) => {
                if !self.block_if_live(ctx) {
                    self.document_cmd(c, ctx);
                }
                true
            }
            AppCommand::File(f) => {
                if !self.block_if_live(ctx) {
                    self.file_cmd(f, ctx);
                }
                true
            }
            _ => false,
        };
        self.sync_after(ctx);
        handled
    }

    fn frame(&mut self, f: &mut FrameCtx) {
        self.frame_tick(f);
    }

    fn viewport_input(&mut self, input: &ViewportPointer, ctx: &mut BackendCtx) -> bool {
        let used = self.sketch_viewport(input, ctx) || self.assembly_viewport(input, ctx) || self.hole_viewport(input, ctx);
        self.sync_after(ctx);
        used
    }

    fn pane_ui(&mut self, pane: BackendPane, ui: &mut egui::Ui, ctx: &mut UiCtx) -> bool {
        match pane {
            BackendPane::Variables => {
                self.variables_pane(ui, ctx);
                true
            }
            BackendPane::Properties => self.sketch_panel(ui, ctx) || self.editor_panel(ui, ctx),
            BackendPane::FeatureTree => {
                self.editors_set_style(ctx.theme, &ctx.settings.units);
                self.editor_tree_ui(ui, ctx)
            }
        }
    }

    fn wants_keyboard(&self) -> bool {
        self.sketch_wants_keyboard()
    }

    fn windows(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        self.tool_windows(ctx, u);
        self.resolution_window(ctx, u);
        self.export_windows(ctx, u);
        self.print_window(ctx, u);
        self.parts_library_window(ctx, u);
        self.ai_link_tick(ctx, u);
    }

    fn analysis_overlay(&self) -> Option<std::sync::Arc<crate::scene::analysis::AnalysisOverlay>> {
        if self.active_kind() == crate::commands::DocKind::PartStudio { self.print.overlay() } else { None }
    }

    fn central_ui(&mut self, ui: &mut egui::Ui, u: &mut UiCtx) -> bool {
        self.editor_central_ui(ui, u)
    }

    fn underlays(&self) -> Vec<crate::scene::underlay::UnderlayQuad> {
        self.underlay_quads()
    }
}
