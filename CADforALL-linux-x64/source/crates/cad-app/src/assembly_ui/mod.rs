//! Assembly editor component (Onshape-like) hosted by the model backend.
//!
//! The host owns the document; every call receives the `cad_assembly::Assembly`
//! being edited plus a [`PartLibrary`] describing the part-studio bodies that
//! instances reference (`PartRef::Part("<studio item id>/<body id>")`).
//!
//! Host integration per frame (assembly tab active):
//! 1. `scene(asm, parts)` → render in the 3D viewport, `highlights()` for selection.
//! 2. Route viewport hover/click/drag into `handle_viewport` (with the cursor ray).
//! 3. Route actions (toolbar/menu/keys) into `handle_action`, tree commands into `handle_tree`.
//! 4. Show `tree(asm)` in the feature-tree pane and `ui_panel` in the properties pane.
//! 5. On [`AsmEvent::Changed`] record an undo step and store the assembly.

mod actions;
mod analysis;
mod dialogs;
pub mod ids;
pub mod infer;
pub mod library;
mod panel;
mod scene_build;
pub mod state;
mod tools;
mod tree;
pub mod triad;
pub mod types;
mod viewport;

pub use library::{make_part_ref, split_part_ref, PartEntry, PartLibrary};
pub use types::{AsmCtx, AsmDrag, AsmEvent, AsmViewportInput, DragPhase};

use crate::commands::TreeCommand;
use crate::input::Action;
use crate::scene::{Highlights, RenderScene, SceneRef};
use crate::settings::units::UnitSettings;
use crate::theme::Theme;
use crate::ui::widgets::tree::TreeItem;
use cad_assembly::Assembly;
use state::*;

/// Toolbar groups for the assembly context (the host's toolbar may show them).
pub const ASSEMBLY_TOOLBAR: &[&[Action]] = &[
    &[Action::AsmInsert, Action::StandardPart, Action::AsmTransform],
    &[
        Action::AsmMateFastened,
        Action::AsmMateRevolute,
        Action::AsmMateSlider,
        Action::AsmMateCylindrical,
        Action::AsmMatePlanar,
        Action::AsmMateBall,
        Action::AsmMatePinSlot,
        Action::AsmMateParallel,
        Action::AsmMateTangent,
    ],
    &[Action::AsmLinearPattern, Action::AsmCircularPattern, Action::AsmGroup],
    &[Action::AsmAnimate, Action::AsmInterference, Action::AsmExplode, Action::AsmBom],
];

pub struct AssemblyEditor {
    pub(crate) sel: Selection,
    pub(crate) tool: Tool,
    pub(crate) dialog: Option<ActiveDialog>,
    pub(crate) drag: Option<DragState>,
    /// Inferred connector under the cursor (mate tool) or hovered instance.
    pub(crate) hover: Option<ConnectorPick>,
    pub(crate) hover_ref: Option<SceneRef>,
    pub(crate) explode: ExplodeState,
    pub(crate) panel_view: PanelView,
    pub(crate) show_connectors: bool,
    pub(crate) show_interference: bool,
    pub(crate) analysis: Analysis,
    pub(crate) scene_cache: scene_build::SceneCache,
    /// Display units for dialogs (set by the host).
    pub units: UnitSettings,
    /// Theme for dialogs / panel colours (set by the host).
    pub theme: Theme,
}

impl Default for AssemblyEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl AssemblyEditor {
    pub fn new() -> Self {
        AssemblyEditor {
            sel: Selection::default(),
            tool: Tool::None,
            dialog: None,
            drag: None,
            hover: None,
            hover_ref: None,
            explode: ExplodeState::default(),
            panel_view: PanelView::default(),
            show_connectors: false,
            show_interference: true,
            analysis: Analysis::default(),
            scene_cache: scene_build::SceneCache::default(),
            units: UnitSettings::default(),
            theme: Theme::default(),
        }
    }

    /// Keep units / theme in sync with the application settings.
    pub fn set_style(&mut self, theme: &Theme, units: &UnitSettings) {
        if &self.theme != theme {
            self.theme = theme.clone();
            self.scene_cache.invalidate();
        }
        if &self.units != units {
            self.units = units.clone();
        }
    }

    /// Render scene: transformed instances, connector triads, highlights.
    pub fn scene(&mut self, asm: &Assembly, parts: &PartLibrary) -> RenderScene {
        self.scene_ref(asm, parts).clone()
    }

    /// Like [`Self::scene`] without cloning (cached between frames).
    pub fn scene_ref(&mut self, asm: &Assembly, parts: &PartLibrary) -> &RenderScene {
        scene_build::scene(self, asm, parts)
    }

    /// Selection / hover for the viewport's highlight pass.
    pub fn highlights(&self) -> Highlights {
        scene_build::highlights(self)
    }

    pub fn handle_action(&mut self, a: Action, asm: &mut Assembly, parts: &PartLibrary, ctx: &mut AsmCtx) -> bool {
        actions::handle(self, a, asm, parts, ctx)
    }

    pub fn handle_viewport(&mut self, input: &AsmViewportInput, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
        viewport::handle(self, input, asm, parts)
    }

    /// Instances, mates and groups for the feature-tree pane.
    pub fn tree(&self, asm: &Assembly) -> Vec<TreeItem> {
        tree::items(self, asm)
    }

    /// Tree pane interaction (select, rename, suppress, delete, edit, visibility).
    pub fn handle_tree(&mut self, cmd: &TreeCommand, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
        tree::handle(self, cmd, asm, parts)
    }

    /// Ids of the tree items currently selected (for the tree widget's highlight).
    pub fn selected_tree_ids(&self) -> Vec<u64> {
        let s = &self.sel;
        s.instances.iter().map(|i| i.0).chain(s.mates.iter().map(|m| m.0)).chain(s.groups.iter().map(|g| g.0)).collect()
    }

    /// Properties pane: active tool / dialog, selection properties, BOM, etc.
    pub fn ui_panel(&mut self, ui: &mut egui::Ui, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
        panel::show(self, ui, asm, parts)
    }

    /// True while a tool or dialog wants viewport clicks (host should not orbit on click-drag).
    pub fn is_busy(&self) -> bool {
        self.dialog.is_some() || !matches!(self.tool, Tool::None)
    }

    /// True while an animation is playing (host should keep repainting).
    pub fn wants_repaint(&self) -> bool {
        matches!(&self.tool, Tool::Animate(a) if a.playing) || self.drag.is_some()
    }
}
