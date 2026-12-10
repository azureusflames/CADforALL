//! Central command type. Every UI interaction becomes an [`AppCommand`] pushed
//! into a [`CommandQueue`]; the app drains the queue once per frame in
//! `app::dispatch` and forwards model-level commands to the [`crate::backend::Backend`].

pub mod notify;
pub mod queue;

pub use notify::{Level, Notification};
pub use queue::CommandQueue;

use crate::input::Action;
use crate::render::camera::StandardView;
use crate::scene::{PickResult, SceneRef};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum AppCommand {
    /// A keyboard/menu/toolbar action.
    Action(Action),
    Tree(TreeCommand),
    Dialog(DialogCommand),
    Selection(SelectionCommand),
    Document(DocCommand),
    File(FileCommand),
    Camera(CameraCommand),
    Notify(Notification),
    /// Ask the user to confirm, then run the inner command.
    Confirm { title: String, message: String, then: Box<AppCommand> },
    /// Close the application without asking.
    ForceQuit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    Before,
    After,
    Into,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TreeCommand {
    Select { id: u64, additive: bool },
    Hover(Option<u64>),
    Edit(u64),
    Rename { id: u64, name: String },
    Suppress { id: u64, suppressed: bool },
    ToggleVisibility(u64),
    Delete(u64),
    /// Delete without asking (also deletes dependents).
    DeleteForce(u64),
    /// Roll the history bar so that `index` top-level items are active.
    RollTo(usize),
    /// Roll the history bar to just after this item.
    RollToItem(u64),
    Reorder { id: u64, target: u64, place: DropPlace },
}

#[derive(Clone, Debug, PartialEq)]
pub enum DialogCommand {
    FieldChanged { key: String },
    ActivateSelection { key: String },
    PreviewToggled(bool),
    Ok,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SelectionCommand {
    /// Click in the viewport (None = empty space).
    Click { pick: Option<PickResult>, additive: bool },
    Hover(Option<SceneRef>),
    Set(Vec<SceneRef>),
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DocKind {
    PartStudio,
    Assembly,
    Drawing,
}

impl DocKind {
    pub fn icon(self) -> crate::icons::Icon {
        match self {
            Self::PartStudio => crate::icons::Icon::PartStudio,
            Self::Assembly => crate::icons::Icon::Assembly,
            Self::Drawing => crate::icons::Icon::Drawing,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PartStudio => "Part Studio",
            Self::Assembly => "Assembly",
            Self::Drawing => "Drawing",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DocCommand {
    Activate(u64),
    New(DocKind),
    Close(u64),
    /// Delete the tab's item without asking.
    Delete(u64),
    Rename { id: u64, name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileCommand {
    Open(PathBuf),
    SaveAs(PathBuf),
    Import(PathBuf),
    Export(PathBuf),
    /// Start a new, empty document without asking.
    New,
    /// Show a native file dialog (handled by the GUI), then run the result.
    Pick(FilePick),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilePick {
    Open,
    SaveAs,
    Import,
    Export,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CameraCommand {
    SetView(StandardView),
    ZoomFit,
    /// Look along -normal at the plane through `origin`.
    NormalTo { normal: cad_core::DVec3, up: cad_core::DVec3 },
}
