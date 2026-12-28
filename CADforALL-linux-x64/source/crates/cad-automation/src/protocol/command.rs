//! Every command of the protocol (`{"cmd": "<snake_case name>", ...}`).
//!
//! Plane / axis / face / edge arguments are kept as raw JSON (`Value`) and
//! parsed by `crate::select` / `crate::features::refs`, which give precise,
//! actionable error messages.

pub use super::params_doc::*;
pub use super::params_face::*;
pub use super::params_hole::*;
pub use super::params_mech::*;
pub use super::params_model::*;
pub use super::params_parts::*;
pub use super::params_query::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    // ---- document ----
    NewDocument(NewDocument),
    Open(PathArg),
    Save(SaveArgs),
    Info(Empty),
    SetUnits(SetUnits),
    SetResolution(SetResolution),
    SetActiveStudio(StudioArg),
    // ---- feature history ----
    ListFeatures(Empty),
    GetFeature(FeatureArg),
    AddFeature(AddFeature),
    UpdateFeature(UpdateFeature),
    DeleteFeature(DeleteFeature),
    RenameFeature(RenameFeature),
    Suppress(Suppress),
    SetRollback(SetRollback),
    MoveFeature(MoveFeature),
    Undo(Empty),
    Redo(Empty),
    // ---- variables ----
    SetVariable(SetVariable),
    ListVariables(Empty),
    DeleteVariable(NameArg),
    // ---- sketches ----
    CreateSketch(CreateSketch),
    AddSketchEntities(AddSketchEntities),
    AddSketchConstraint(AddSketchConstraint),
    GetSketch(SketchArg),
    AddImageUnderlay(crate::sketch::underlay_cmd::AddImageUnderlay),
    // ---- convenience features ----
    Extrude(Box<Extrude>),
    Revolve(Revolve),
    Fillet(Fillet),
    Chamfer(Chamfer),
    Shell(Shell),
    Pattern(Box<Pattern>),
    Mirror(Mirror),
    Primitive(Box<Primitive>),
    Boolean(Boolean),
    Gear(Box<Gear>),
    Thread(Box<Thread>),
    Hole(Box<Hole>),
    ListStandardParts(ListStandardParts),
    InsertStandardPart(Box<InsertStandardPart>),
    Fit(Fit),
    OffsetFace(OffsetFace),
    MoveFace(MoveFace),
    DeleteFace(DeleteFace),
    ReplaceFace(ReplaceFace),
    Draft(Draft),
    // ---- geometry queries ----
    ListFaces(ListGeom),
    ListEdges(ListGeom),
    Select(SelectArgs),
    Measure(Measure),
    MassProperties(MassArgs),
    BoundingBox(BodiesArg),
    // ---- files / pictures ----
    Export(Export),
    Import(Import),
    RenderView(Box<RenderView>),
    // ---- inspection (print checks) ----
    PrintCheck(crate::inspect::params::PrintCheck),
    SuggestOrientation(crate::inspect::params::SuggestOrientation),
    SplitForBed(crate::inspect::params::SplitForBed),
    // ---- meta ----
    DescribeSchema(DescribeSchema),
    Batch(Batch),
}

impl Command {
    /// Commands that never change the document.
    pub fn is_read_only(&self) -> bool {
        use Command::*;
        matches!(
            self,
            Info(_) | ListFeatures(_) | GetFeature(_) | ListVariables(_) | GetSketch(_) | ListFaces(_) | ListEdges(_) | Select(_)
                | Measure(_) | MassProperties(_) | BoundingBox(_) | Export(_) | RenderView(_) | PrintCheck(_) | DescribeSchema(_) | ListStandardParts(_)
        )
    }
}
