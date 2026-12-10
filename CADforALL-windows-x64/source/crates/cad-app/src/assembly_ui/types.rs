//! Public input/output types of the assembly editor.

use crate::scene::PickResult;
use cad_core::DVec3;

/// What the editor asks the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum AsmEvent {
    /// The assembly was modified: record an undo step and store it in the document.
    Changed,
    /// Text for the status bar.
    Status(String),
    /// A user-facing notification (toast).
    Notify(String),
    /// Ask the host to zoom the viewport to fit.
    ZoomFit,
}

/// Context passed to [`super::AssemblyEditor::handle_action`].
#[derive(Debug, Default)]
pub struct AsmCtx {
    pub events: Vec<AsmEvent>,
}

impl AsmCtx {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, e: AsmEvent) {
        self.events.push(e);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// A left-button drag in the viewport (the host decides when a drag moves
/// an instance instead of orbiting: e.g. when the press hit an instance).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AsmDrag {
    pub phase: DragPhase,
    /// Pick under the cursor when the drag started.
    pub start: Option<PickResult>,
}

/// One frame of viewport input routed to the editor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AsmViewportInput {
    /// Pick under the cursor (pre-selection).
    pub hover: Option<PickResult>,
    /// A completed click this frame: `Some(pick)` (None inside = empty space).
    pub click: Option<Option<PickResult>>,
    pub drag: Option<AsmDrag>,
    /// World-space ray under the cursor (origin, unit direction).
    pub cursor_ray: Option<(DVec3, DVec3)>,
    /// Camera viewing direction (from the eye into the scene).
    pub view_dir: DVec3,
    pub modifiers: egui::Modifiers,
}

/// Intersect a ray with the plane through `point` with normal `n`.
pub fn ray_plane(ray: (DVec3, DVec3), point: DVec3, n: DVec3) -> Option<DVec3> {
    let denom = ray.1.dot(n);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = (point - ray.0).dot(n) / denom;
    Some(ray.0 + ray.1 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_hits_plane() {
        let p = ray_plane((DVec3::new(0.0, 0.0, 10.0), DVec3::NEG_Z), DVec3::new(5.0, 5.0, 2.0), DVec3::Z).unwrap();
        assert!((p - DVec3::new(0.0, 0.0, 2.0)).length() < 1e-12);
        assert!(ray_plane((DVec3::ZERO, DVec3::X), DVec3::Z, DVec3::Z).is_none());
    }
}
