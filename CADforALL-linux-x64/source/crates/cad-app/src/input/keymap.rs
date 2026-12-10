//! Action -> shortcut bindings, conflict detection and dispatch.

use super::action::{Action, ActionContext};
use super::chord::KeyChord;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Persisted as `{ "ActionId": ["Ctrl+S", ...] }`; unknown ids are ignored and
/// actions missing from the file get their defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, Vec<KeyChord>>", into = "BTreeMap<String, Vec<KeyChord>>")]
pub struct KeyMap {
    bindings: BTreeMap<Action, Vec<KeyChord>>,
}

impl Default for KeyMap {
    fn default() -> Self {
        let bindings = Action::ALL.iter().map(|a| (*a, Self::defaults_for(*a))).collect();
        Self { bindings }
    }
}

impl From<BTreeMap<String, Vec<KeyChord>>> for KeyMap {
    fn from(m: BTreeMap<String, Vec<KeyChord>>) -> Self {
        let mut km = KeyMap::default();
        for (id, chords) in m {
            if let Some(a) = Action::from_id(&id) {
                km.bindings.insert(a, chords);
            }
        }
        km
    }
}

impl From<KeyMap> for BTreeMap<String, Vec<KeyChord>> {
    fn from(k: KeyMap) -> Self {
        k.bindings.into_iter().map(|(a, c)| (a.id().to_owned(), c)).collect()
    }
}

/// Two actions sharing a chord in overlapping contexts.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub chord: KeyChord,
    pub actions: Vec<Action>,
}

impl KeyMap {
    pub fn defaults_for(a: Action) -> Vec<KeyChord> {
        a.default_chords().iter().filter_map(|s| KeyChord::parse(s)).collect()
    }

    pub fn chords(&self, a: Action) -> &[KeyChord] {
        self.bindings.get(&a).map(Vec::as_slice).unwrap_or(&[])
    }

    /// First shortcut as text, for menus and tooltips.
    pub fn shortcut_text(&self, a: Action) -> Option<String> {
        self.chords(a).first().map(ToString::to_string)
    }

    pub fn set(&mut self, a: Action, chords: Vec<KeyChord>) {
        self.bindings.insert(a, chords);
    }

    pub fn add(&mut self, a: Action, c: KeyChord) {
        let v = self.bindings.entry(a).or_default();
        if !v.contains(&c) {
            v.push(c);
        }
    }

    pub fn remove(&mut self, a: Action, c: KeyChord) {
        if let Some(v) = self.bindings.get_mut(&a) {
            v.retain(|x| *x != c);
        }
    }

    pub fn reset(&mut self, a: Action) {
        self.bindings.insert(a, Self::defaults_for(a));
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    /// Other actions that would conflict if `c` were bound to `a`.
    pub fn conflicts_with(&self, a: Action, c: KeyChord) -> Vec<Action> {
        self.bindings
            .iter()
            .filter(|(o, chords)| **o != a && o.context().overlaps(a.context()) && chords.contains(&c))
            .map(|(o, _)| *o)
            .collect()
    }

    /// All conflicts in the map.
    pub fn conflicts(&self) -> Vec<Conflict> {
        let mut out: Vec<Conflict> = Vec::new();
        for (a, chords) in &self.bindings {
            for c in chords {
                let others = self.conflicts_with(*a, *c);
                if others.is_empty() || out.iter().any(|x| x.chord == *c && x.actions.contains(a)) {
                    continue;
                }
                let mut actions = vec![*a];
                actions.extend(others);
                out.push(Conflict { chord: *c, actions });
            }
        }
        out
    }

    /// Resolve a chord in the given mode (sketch-specific bindings win in sketch mode).
    pub fn lookup(&self, c: KeyChord, sketch_mode: bool) -> Option<Action> {
        let active = |ctx: ActionContext| match ctx {
            ActionContext::Global => true,
            ActionContext::Sketch => sketch_mode,
            ActionContext::Modeling => !sketch_mode,
        };
        let mut found: Option<Action> = None;
        for (a, chords) in &self.bindings {
            if active(a.context()) && chords.contains(&c)
                && (found.is_none() || a.context() != ActionContext::Global) {
                    found = Some(*a);
                }
        }
        found
    }

    /// Read key presses from egui input and map them to actions.
    /// Skips events while a text field has focus (except Escape).
    pub fn collect(&self, ctx: &egui::Context, sketch_mode: bool) -> Vec<Action> {
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input(|i| {
            let mut out = Vec::new();
            for ev in &i.events {
                if let egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers, .. } = ev {
                    if typing && *key != egui::Key::Escape {
                        continue;
                    }
                    let hit = self.lookup(KeyChord::from_event(*key, *modifiers), sketch_mode).or_else(|| {
                        physical_key.and_then(|p| self.lookup(KeyChord::from_event(p, *modifiers), sketch_mode))
                    });
                    out.extend(hit);
                }
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_conflicts() {
        let km = KeyMap::default();
        assert_eq!(km.conflicts(), vec![], "default keymap conflicts");
    }

    #[test]
    fn context_separates_bindings() {
        let km = KeyMap::default();
        let f = KeyChord::parse("Shift+F").unwrap();
        assert_eq!(km.lookup(f, true), Some(Action::SketchFillet));
        assert_eq!(km.lookup(f, false), Some(Action::Fillet));
    }

    #[test]
    fn conflict_detected_and_json_roundtrip() {
        let mut km = KeyMap::default();
        let c = KeyChord::parse("Ctrl+S").unwrap();
        km.add(Action::Open, c);
        assert!(km.conflicts_with(Action::Open, c).contains(&Action::Save));
        let json = serde_json::to_string(&km).unwrap();
        let back: KeyMap = serde_json::from_str(&json).unwrap();
        assert_eq!(km, back);
    }
}
