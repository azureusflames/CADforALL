//! Public input/output types of the sketch editor component.

use crate::scene::SceneRef;
use cad_core::DVec2;

/// Per-frame viewport input, already mapped to the sketch plane by the host.
#[derive(Clone, Debug, Default)]
pub struct ViewportInput {
    /// Cursor projected on the sketch plane (sketch coordinates); `None` when
    /// the cursor is outside the viewport or the plane is seen edge-on.
    pub cursor_plane: Option<DVec2>,
    /// Millimetres per screen pixel at the plane (pick / snap tolerances, glyph sizes).
    pub pixel_size: f64,
    /// Primary button went down this frame.
    pub primary_pressed: bool,
    /// Primary button went up this frame.
    pub primary_released: bool,
    /// Primary click (press + release without drag).
    pub primary_clicked: bool,
    pub double_clicked: bool,
    /// Primary button held and moved past the drag threshold.
    pub dragging: bool,
    /// Cursor motion on the plane since the previous frame while dragging.
    pub drag_delta_plane: DVec2,
    pub modifiers: egui::Modifiers,
    /// Sketch item under the cursor according to the renderer's picking
    /// (optional; the editor also picks in plane space itself).
    pub hovered_sketch_item: Option<SketchHit>,
    /// Text typed this frame (only consumed while a dimension value is being
    /// typed). Use `'\u{8}'` for Backspace, `'\n'` for Enter, `'\u{1b}'` for Escape.
    pub keys_typed: String,
}

/// What the cursor is over, in sketch terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SketchHit {
    /// Point or curve entity.
    Entity(u64),
    /// Dimension (its constraint id).
    Dimension(u64),
    /// Geometric constraint glyph (its constraint id).
    Constraint(u64),
}

impl SketchHit {
    /// Convert a renderer pick of sketch `sketch` (the overlay id) into a hit.
    pub fn from_scene_ref(r: &SceneRef, sketch: u64) -> Option<SketchHit> {
        match *r {
            SceneRef::SketchEntity { sketch: s, entity } if s == sketch => Some(SketchHit::Entity(entity)),
            SceneRef::SketchDimension { sketch: s, dimension } if s == sketch => Some(SketchHit::Dimension(dimension)),
            _ => None,
        }
    }

    pub fn entity(self) -> Option<u64> {
        match self {
            SketchHit::Entity(e) => Some(e),
            _ => None,
        }
    }

    /// Constraint id of a dimension or glyph hit.
    pub fn constraint(self) -> Option<u64> {
        match self {
            SketchHit::Dimension(c) | SketchHit::Constraint(c) => Some(c),
            SketchHit::Entity(_) => None,
        }
    }
}

/// Events reported to the host.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchEvent {
    /// The sketch was mutated: the host should update its live copy / preview.
    Changed,
    /// The user finished the sketch (accept).
    Finished,
    /// The user cancelled the sketch (discard edits).
    Cancelled,
    /// New status text (DOF / fully constrained / conflicts / tool prompt).
    Status(String),
    /// A dimension value edit was started (the editor shows an inline field;
    /// the host may additionally focus the properties pane).
    RequestDimensionEdit { constraint: u64 },
}
