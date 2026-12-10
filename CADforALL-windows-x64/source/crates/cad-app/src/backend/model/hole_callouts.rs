//! Hole callouts of a drawing's source part studio (drawing editor hook).

use super::ModelBackend;

impl ModelBackend {
    /// One callout per Hole feature of the drawing's source studio.
    pub(crate) fn drawing_hole_callouts(&self, drawing: u64) -> Vec<String> {
        let src = self.session.doc.drawings.iter().find(|d| d.id.0 == drawing).map(|d| d.source);
        src.and_then(|s| self.session.result(s)).map(|r| r.holes.iter().map(|h| h.callout(true)).collect()).unwrap_or_default()
    }
}
