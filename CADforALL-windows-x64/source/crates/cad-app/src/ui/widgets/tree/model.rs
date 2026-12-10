//! Generic tree item used by the feature tree pane.

use crate::icons::Icon;

#[derive(Clone, Debug, PartialEq)]
pub struct TreeItem {
    pub id: u64,
    pub label: String,
    pub icon: Icon,
    pub suppressed: bool,
    /// Regeneration error message, shown in red with tooltip.
    pub error: Option<String>,
    pub warning: Option<String>,
    /// `None` = no visibility toggle (features); Some(v) for parts/planes/sketches.
    pub visible: Option<bool>,
    /// Can be dragged / rolled back (history features). Fixed items (origin, default planes) are not.
    pub movable: bool,
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    pub fn new(id: u64, label: &str, icon: Icon) -> Self {
        Self { id, label: label.into(), icon, suppressed: false, error: None, warning: None, visible: None, movable: true, children: Vec::new() }
    }

    pub fn fixed(mut self) -> Self {
        self.movable = false;
        self
    }

    pub fn with_visibility(mut self, v: bool) -> Self {
        self.visible = Some(v);
        self
    }

    pub fn with_children(mut self, c: Vec<TreeItem>) -> Self {
        self.children = c;
        self
    }

    /// Depth-first search.
    pub fn find(items: &[TreeItem], id: u64) -> Option<&TreeItem> {
        items.iter().find_map(|i| if i.id == id { Some(i) } else { Self::find(&i.children, id) })
    }

    pub fn find_mut(items: &mut [TreeItem], id: u64) -> Option<&mut TreeItem> {
        for i in items.iter_mut() {
            if i.id == id {
                return Some(i);
            }
            if let Some(f) = Self::find_mut(&mut i.children, id) {
                return Some(f);
            }
        }
        None
    }

    /// Remove an item anywhere in the tree, returning it.
    pub fn remove(items: &mut Vec<TreeItem>, id: u64) -> Option<TreeItem> {
        if let Some(pos) = items.iter().position(|i| i.id == id) {
            return Some(items.remove(pos));
        }
        items.iter_mut().find_map(|i| Self::remove(&mut i.children, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_and_remove_nested() {
        let mut v = vec![TreeItem::new(1, "a", Icon::Feature).with_children(vec![TreeItem::new(2, "b", Icon::Feature)])];
        assert_eq!(TreeItem::find(&v, 2).unwrap().label, "b");
        assert!(TreeItem::remove(&mut v, 2).is_some());
        assert!(TreeItem::find(&v, 2).is_none());
    }
}
