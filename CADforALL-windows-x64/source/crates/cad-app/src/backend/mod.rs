//! INTEGRATION POINT: the document/model layer plugs into the GUI by
//! implementing [`Backend`]. The GUI only reads a [`BackendView`] and forwards
//! model-level [`AppCommand`]s; the backend answers with [`BackendEvent`]s.
//!
//! A few optional hooks (with empty default implementations) let the backend
//! draw backend-owned UI (variables pane, measure/mass windows, assembly and
//! drawing editors) and receive raw viewport pointer input (sketch mode).
//!
//! [`model::ModelBackend`] is the real implementation on top of `cad_model::Session`.

pub mod model;

use crate::commands::{AppCommand, CommandQueue, DocKind, Notification};
use crate::scene::{PickResult, RenderScene, SceneRef};
use crate::settings::units::UnitSettings;
use crate::settings::Settings;
use crate::theme::Theme;
use crate::ui::widgets::dialog::FeatureDialog;
use crate::ui::widgets::tree::TreeItem;
use cad_core::DVec3;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct DocTab {
    pub id: u64,
    pub name: String,
    pub kind: DocKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum SolverStatus {
    #[default]
    Idle,
    Solved,
    UnderConstrained { dof: u32 },
    OverConstrained,
    Failed(String),
    Regenerating,
    /// Free text from the sketch editor (DOF / conflicts / tool prompt).
    Text(String),
}

impl SolverStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "Ready".into(),
            Self::Solved => "Fully defined".into(),
            Self::UnderConstrained { dof } => format!("Under-defined ({dof} DOF)"),
            Self::OverConstrained => "Over-constrained".into(),
            Self::Failed(e) => format!("Failed: {e}"),
            Self::Regenerating => "Regenerating…".into(),
            Self::Text(t) => t.clone(),
        }
    }
}

/// Read-only snapshot the GUI renders each frame.
pub struct BackendView<'a> {
    pub document_name: &'a str,
    pub dirty: bool,
    pub scene: &'a RenderScene,
    pub tree: &'a [TreeItem],
    /// Parts list shown below the feature list.
    pub parts: &'a [TreeItem],
    /// Number of active top-level tree items (rollback bar position).
    pub rollback: usize,
    pub tabs: &'a [DocTab],
    pub active_tab: u64,
    pub sketch_mode: bool,
    pub solver: SolverStatus,
    pub can_undo: bool,
    pub can_redo: bool,
}

impl BackendView<'_> {
    pub fn active_kind(&self) -> DocKind {
        self.tabs.iter().find(|t| t.id == self.active_tab).map(|t| t.kind).unwrap_or(DocKind::PartStudio)
    }
}

/// What the backend asks the GUI to do in response to a command.
#[derive(Clone, Debug, PartialEq)]
pub enum BackendEvent {
    Notify(Notification),
    OpenDialog(FeatureDialog),
    /// Replace the open dialog's content (re-evaluated values, field visibility,
    /// remapped selections). Ignored when no dialog is open.
    ReplaceDialog(FeatureDialog),
    /// Replace the open dialog's error text (e.g. preview failed).
    DialogError(Option<String>),
    CloseDialog,
    SetSelection(Vec<SceneRef>),
    ZoomFit,
    /// Turn the camera to look at a plane (e.g. entering a sketch).
    LookAt { normal: cad_core::DVec3, up: cad_core::DVec3 },
    /// Ask the GUI to run a command (confirmation prompts, file pickers…).
    Command(AppCommand),
    /// A document was opened from / saved to this path (recent-files list).
    DocumentPath(PathBuf),
}

/// Context passed along with each command.
pub struct BackendCtx<'a> {
    pub selection: &'a [SceneRef],
    pub units: &'a UnitSettings,
    /// The open feature dialog (for DialogCommand handling).
    pub dialog: Option<&'a FeatureDialog>,
    pub events: Vec<BackendEvent>,
}

impl BackendCtx<'_> {
    pub fn notify(&mut self, n: Notification) {
        self.events.push(BackendEvent::Notify(n));
    }
}

/// Raw pointer state of the 3D viewport for one frame (used in sketch mode).
#[derive(Clone, Debug, Default)]
pub struct ViewportPointer {
    /// Cursor ray (origin, unit direction) when the cursor is over the viewport.
    pub ray: Option<(DVec3, DVec3)>,
    /// World millimetres per screen point at the camera target.
    pub world_per_point: f64,
    pub primary_pressed: bool,
    pub primary_released: bool,
    pub primary_down: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub modifiers: egui::Modifiers,
    /// Renderer pick under the cursor.
    pub hovered: Option<PickResult>,
    /// Typed text + editing keys (`\u{8}` backspace, `\n` enter, `\u{1b}` escape).
    pub keys_typed: String,
}

/// Panes whose content the backend draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendPane {
    Variables,
    /// Properties pane when no feature dialog is open (return false to show the default content).
    Properties,
    /// Feature-tree pane (return false to show the default tree).
    FeatureTree,
}

/// What backend UI hooks may read / push.
pub struct UiCtx<'a> {
    pub theme: &'a Theme,
    pub settings: &'a Settings,
    pub selection: &'a [SceneRef],
    pub queue: &'a mut CommandQueue,
}

/// Per-frame context: the backend may adjust settings (e.g. document units).
pub struct FrameCtx<'a> {
    pub settings: &'a mut Settings,
    /// Set to true when `settings` was changed (they get persisted).
    pub settings_changed: bool,
    pub queue: &'a mut CommandQueue,
    pub time: f64,
}

pub trait Backend {
    fn view(&self) -> BackendView<'_>;
    /// Handle a model-level command. Return false if not handled (GUI may warn).
    fn handle(&mut self, cmd: &AppCommand, ctx: &mut BackendCtx) -> bool;
    /// Called once per frame before the UI is built (settings sync, autosave…).
    fn frame(&mut self, _f: &mut FrameCtx) {}
    /// Viewport pointer input. Return true when consumed (the GUI then does
    /// not treat clicks as selection).
    fn viewport_input(&mut self, _input: &ViewportPointer, _ctx: &mut BackendCtx) -> bool {
        false
    }
    /// Draw a backend-owned pane. Return false to fall back to default content.
    fn pane_ui(&mut self, _pane: BackendPane, _ui: &mut egui::Ui, _ctx: &mut UiCtx) -> bool {
        false
    }
    /// True while the backend needs raw typing (e.g. a sketch dimension value):
    /// keyboard shortcuts are suppressed.
    fn wants_keyboard(&self) -> bool {
        false
    }
    /// Floating windows owned by the backend (measure, mass properties…).
    fn windows(&mut self, _ctx: &egui::Context, _u: &mut UiCtx) {}
    /// Analysis overlay (print checks) drawn over the bodies in the viewport.
    fn analysis_overlay(&self) -> Option<std::sync::Arc<crate::scene::analysis::AnalysisOverlay>> {
        None
    }
    /// Image underlays to draw (ADR-031).
    fn underlays(&self) -> Vec<crate::scene::underlay::UnderlayQuad> {
        Vec::new()
    }
    /// Draw the graphics area instead of the 3D viewport (assembly/drawing tabs).
    /// Return true when drawn.
    fn central_ui(&mut self, _ui: &mut egui::Ui, _u: &mut UiCtx) -> bool {
        false
    }
}
