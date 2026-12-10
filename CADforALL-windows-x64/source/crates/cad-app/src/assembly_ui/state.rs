//! Editor state types: selection, active tool, open dialog, view options.

use super::infer::Inferred;
use cad_assembly::util::{ExplodeStep, Interference};
use cad_assembly::{Assembly, ConnectorId, DofReport, GroupId, InstanceId, MateId, MateKind, SolveReport};
use cad_core::{DMat4, DVec3};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub instances: Vec<InstanceId>,
    pub mates: Vec<MateId>,
    pub groups: Vec<GroupId>,
}

impl Selection {
    pub fn clear(&mut self) {
        *self = Selection::default();
    }
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty() && self.mates.is_empty() && self.groups.is_empty()
    }
    pub fn toggle_instance(&mut self, id: InstanceId, additive: bool) {
        if !additive {
            let only = self.instances == [id];
            self.clear();
            if !only {
                self.instances.push(id);
            }
            return;
        }
        if let Some(i) = self.instances.iter().position(|x| *x == id) {
            self.instances.remove(i);
        } else {
            self.instances.push(id);
        }
    }
}

/// A connector picked (or hovered) on an instance, not yet stored in the assembly
/// unless `existing` is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConnectorPick {
    pub instance: InstanceId,
    pub inferred: Inferred,
    /// An existing connector that was clicked (its triad).
    pub existing: Option<ConnectorId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MateTool {
    pub kind: MateKind,
    pub first: Option<ConnectorPick>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimateTool {
    pub mate: MateId,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub playing: bool,
    pub forward: bool,
    /// Steps per second while playing (fraction of the range).
    pub speed: f64,
    pub snapshot: Assembly,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    None,
    /// Insert parts list; `pending` = part waiting for a viewport click.
    Insert { pending: Option<String>, filter: String },
    Mate(MateTool),
    Animate(AnimateTool),
}

/// What the open feature dialog edits.
#[derive(Clone, Debug, PartialEq)]
pub enum DialogPurpose {
    Mate { mate: MateId, new: bool },
    Transform { instances: Vec<InstanceId> },
    LinearPattern { seeds: Vec<InstanceId> },
    CircularPattern { seeds: Vec<InstanceId> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveDialog {
    pub dialog: crate::ui::widgets::dialog::FeatureDialog,
    pub purpose: DialogPurpose,
    /// Assembly state before the dialog opened (restored on cancel).
    pub snapshot: Assembly,
    /// State the preview is applied to (e.g. snapshot + the new mate, unsolved).
    pub base: Assembly,
    /// Picks routed into the dialog's selection fields (with hit points).
    pub picks: Vec<crate::scene::PickResult>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DragState {
    pub instance: InstanceId,
    /// Grab point in instance-local coordinates.
    pub local: DVec3,
    /// Plane the cursor moves on (through the grab point, facing the camera).
    pub plane_point: DVec3,
    pub plane_normal: DVec3,
    /// Use the mate solver (instance is constrained) or translate freely.
    pub solve: bool,
    /// Instances moved together when translating freely, with start transforms.
    pub free_set: Vec<(InstanceId, DMat4)>,
    pub moved: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExplodeState {
    pub enabled: bool,
    pub progress: f64,
    pub factor: f64,
    pub steps: Vec<ExplodeStep>,
}

impl Default for ExplodeState {
    fn default() -> Self {
        ExplodeState { enabled: false, progress: 1.0, factor: 1.0, steps: Vec::new() }
    }
}

/// Which extra panel section is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PanelView {
    #[default]
    Properties,
    Bom,
    Interference,
    Explode,
}

/// Cached analysis results (recomputed when the assembly changes).
#[derive(Clone, Debug, Default)]
pub struct Analysis {
    pub key: u64,
    pub dof: Option<DofReport>,
    pub solve: Option<SolveReport>,
    pub interference: Option<Vec<Interference>>,
}
