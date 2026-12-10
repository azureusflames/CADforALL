//! Hover / selection state rendered on top of the scene.

use super::SceneRef;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Highlights {
    /// Pre-selection under the cursor.
    pub hovered: Option<SceneRef>,
    pub selected: Vec<SceneRef>,
}

impl Highlights {
    pub fn is_selected(&self, r: &SceneRef) -> bool {
        self.selected.contains(r)
    }

    pub fn toggle(&mut self, r: SceneRef) {
        if let Some(i) = self.selected.iter().position(|s| *s == r) {
            self.selected.remove(i);
        } else {
            self.selected.push(r);
        }
    }

    pub fn add(&mut self, r: SceneRef) {
        if !self.is_selected(&r) {
            self.selected.push(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_adds_and_removes() {
        let mut h = Highlights::default();
        h.toggle(SceneRef::Plane(1));
        assert!(h.is_selected(&SceneRef::Plane(1)));
        h.toggle(SceneRef::Plane(1));
        assert!(h.selected.is_empty());
    }
}
