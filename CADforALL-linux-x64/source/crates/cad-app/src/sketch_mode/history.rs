//! Local undo/redo of sketch edits while the editor is open.

use cad_sketch::Sketch;

const DEPTH: usize = 100;

#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Sketch>,
    redo: Vec<Sketch>,
}

impl History {
    /// Remember the state before an edit.
    pub fn push(&mut self, before: Sketch) {
        if self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &Sketch) -> Option<Sketch> {
        let s = self.undo.pop()?;
        self.redo.push(current.clone());
        Some(s)
    }

    pub fn redo(&mut self, current: &Sketch) -> Option<Sketch> {
        let s = self.redo.pop()?;
        self.undo.push(current.clone());
        Some(s)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
