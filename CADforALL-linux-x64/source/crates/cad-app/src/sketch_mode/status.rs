//! Solving and status text (DOF / fully constrained / conflicts / tool prompt).

use super::api::SketchEvent;
use super::describe::constraint_label;
use super::editor::SketchEditor;
use cad_sketch::SolveStatus;

impl SketchEditor {
    /// Solve the sketch in place.
    pub(super) fn solve(&mut self) {
        self.report = cad_sketch::solve(&mut self.sketch);
    }

    /// Constraint status sentence.
    pub fn constraint_status(&self) -> String {
        let mut s = match &self.report.status {
            SolveStatus::FullyConstrained => "Fully constrained".to_string(),
            SolveStatus::UnderConstrained { dof } => format!("Under-constrained: {dof} DOF remaining"),
            SolveStatus::OverConstrained { conflicting } => {
                let names: Vec<String> = conflicting
                    .iter()
                    .filter_map(|id| self.sketch.constraints.get(id))
                    .map(|c| constraint_label(&self.sketch, c))
                    .collect();
                format!("Over-constrained — conflicting: {}", names.join("; "))
            }
            SolveStatus::Failed => "Solve failed".to_string(),
        };
        if !self.report.invalid.is_empty() {
            s.push_str(&format!(" ({} invalid constraint(s))", self.report.invalid.len()));
        }
        s
    }

    /// Ids of constraints in conflict.
    pub(super) fn conflicting(&self) -> &[u64] {
        match &self.report.status {
            SolveStatus::OverConstrained { conflicting } => conflicting,
            _ => &[],
        }
    }

    pub(super) fn set_status(&mut self, s: String) -> SketchEvent {
        self.status = s.clone();
        SketchEvent::Status(s)
    }

    /// Recompute the status text ("<constraint status> — <tool prompt>");
    /// returns an event only if it changed.
    pub(super) fn refresh_status(&mut self) -> Vec<SketchEvent> {
        let mut s = self.constraint_status();
        if let Some(t) = &self.tool {
            s = format!("{s} — {}: {}", t.kind().label(), t.hint());
        } else if self.edit.is_some() {
            s = format!("{s} — type a value or expression, Enter to apply");
        }
        if s == self.status { vec![] } else { vec![self.set_status(s)] }
    }
}
