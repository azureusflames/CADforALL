//! Interactive 2D sketch editor (Onshape-like) hosted by the model wiring.
//!
//! COMPONENT CONTRACT ([`SketchEditor`]):
//! * `new(sketch, plane, units)` — takes ownership of a copy of the sketch.
//! * `handle_action(Action) -> bool` — tools, constraint buttons, delete,
//!   escape, confirm, finish, undo/redo (local to the editing session). Events
//!   produced by actions are queued and returned by the next
//!   `handle_viewport` / `ui_panel` call (or [`SketchEditor::take_events`]).
//! * `handle_viewport(&ViewportInput) -> Vec<SketchEvent>` — hover, inference,
//!   clicks, drags (live solve), box selection, inline dimension typing.
//! * `overlay() -> SketchOverlay` — styled geometry, dimensions and decor
//!   (selection, previews, snap glyphs, alignment lines, constraint glyphs).
//! * `ui_panel(&mut Ui) -> Vec<SketchEvent>` — properties-pane content.
//! * `sketch()` / `set_external_geometry(..)`.
//!
//! Module map: [`tools`] (state machines), `infer` (snaps → constraints),
//! `constrain` (constraint buttons), `dim_kind`/`dim_value`/`dim_edit`
//! (dimensions), `overlay` (scene output), `panel` (egui), `gesture` (drag/box).

mod actions;
mod api;
mod constrain;
mod cursor;
mod describe;
mod dim_edit;
mod dim_kind;
mod dim_value;
mod editor;
mod external;
mod gesture;
mod history;
mod infer;
mod measure;
mod overlay;
mod panel;
mod pick;
mod run;
mod selection;
mod status;
mod text;
mod underlay;
pub mod tools;
mod viewport;

#[cfg(test)]
mod tests;

pub use api::{SketchEvent, SketchHit, ViewportInput};
pub use cursor::Cursor;
pub use editor::SketchEditor;
pub use tools::ToolKind;
