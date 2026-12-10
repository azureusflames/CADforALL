//! Undo/redo via compact document snapshots.

use crate::document::Document;

#[derive(Clone, Debug)]
struct Snapshot {
    label: String,
    json: String,
}

/// Snapshot-based undo stack. Call [`History::record`] *before* mutating the
/// document with a label describing the change.
#[derive(Clone, Debug)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pub max_depth: usize,
    /// Number of changes since the last save (for the "modified" marker).
    pub dirty: usize,
}

impl Default for History {
    fn default() -> Self {
        History { undo: Vec::new(), redo: Vec::new(), max_depth: 200, dirty: 0 }
    }
}

fn snap(doc: &Document, label: &str) -> Snapshot {
    // image underlay bytes stay in memory once; snapshots keep only their key (ADR-031)
    let json = cad_sketch::underlay::with_compact_blobs(|| serde_json::to_string(doc).unwrap_or_default());
    Snapshot { label: label.to_string(), json }
}

fn restore(s: &Snapshot) -> Option<Document> {
    serde_json::from_str(&s.json).ok()
}

impl History {
    pub fn record(&mut self, doc: &Document, label: &str) {
        self.undo.push(snap(doc, label));
        if self.undo.len() > self.max_depth {
            let excess = self.undo.len() - self.max_depth;
            self.undo.drain(..excess);
        }
        self.redo.clear();
        self.dirty += 1;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }
    /// Undo: returns the previous document state.
    pub fn undo(&mut self, current: &Document) -> Option<Document> {
        let s = self.undo.pop()?;
        let doc = restore(&s)?;
        self.redo.push(snap(current, &s.label));
        self.dirty += 1;
        Some(doc)
    }
    pub fn redo(&mut self, current: &Document) -> Option<Document> {
        let s = self.redo.pop()?;
        let doc = restore(&s)?;
        self.undo.push(snap(current, &s.label));
        self.dirty += 1;
        Some(doc)
    }
    pub fn redo_clear(&mut self) {
        self.redo.clear();
    }
    pub fn mark_saved(&mut self) {
        self.dirty = 0;
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.dirty = 0;
    }
}
