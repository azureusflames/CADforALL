//! Declarative feature-dialog definition and its live values.
//!
//! ```ignore
//! let d = FeatureDialog::new("extrude", "Extrude", Icon::Extrude)
//!     .selection("profiles", "Faces and sketch regions", &[SelectKind::Face, SelectKind::SketchRegion], None)
//!     .choice("end", "End type", &["Blind", "Through all", "Up to face"])
//!     .quantity("depth", "Depth", QuantityKind::Length, "25 mm")
//!     .flip("flip", "Opposite direction")
//!     .toggle("merge", "Merge with parts", true);
//! ```

use super::quantity::{parse_quantity, QuantityKind, Variables};
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind;
use crate::scene::SceneRef;
use crate::settings::units::UnitSettings;

#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    Quantity { kind: QuantityKind, expr: String, value: Result<f64, String>, min: Option<f64> },
    Selection { filter: Vec<SelectKind>, items: Vec<SceneRef>, max: Option<usize> },
    Choice { options: Vec<String>, selected: usize },
    Toggle(bool),
    Flip(bool),
    Text(String),
    /// Read-only line (derived values, hints); `heading` = section title.
    Info { text: String, heading: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub tooltip: Option<String>,
    pub kind: FieldKind,
    pub visible: bool,
    /// Optional selection fields may stay empty (e.g. "target parts: all").
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeatureDialog {
    /// Feature type id, e.g. "extrude" (interpreted by the backend).
    pub kind: String,
    pub title: String,
    pub icon: Icon,
    pub fields: Vec<Field>,
    /// Key of the selection field receiving viewport clicks.
    pub active_selection: Option<String>,
    pub preview: bool,
    /// Error from the backend (e.g. regeneration failed).
    pub error: Option<String>,
    /// Id of the feature being edited (None = new feature).
    pub editing: Option<u64>,
    /// Document variables available to number fields (`#name`).
    pub variables: std::sync::Arc<Variables>,
    /// Friendly names for selected items (filled by the backend; falls back to `SceneRef::label`).
    pub item_labels: std::collections::HashMap<SceneRef, String>,
}

impl FeatureDialog {
    pub fn new(kind: &str, title: &str, icon: Icon) -> Self {
        Self { kind: kind.into(), title: title.into(), icon, fields: Vec::new(), active_selection: None, preview: true, error: None, editing: None, variables: Default::default(), item_labels: Default::default() }
    }

    fn push(mut self, key: &str, label: &str, kind: FieldKind) -> Self {
        self.fields.push(Field { key: key.into(), label: label.into(), tooltip: None, kind, visible: true, optional: false });
        self
    }

    pub fn quantity(self, key: &str, label: &str, kind: QuantityKind, default: &str) -> Self {
        let value = parse_quantity(default, kind, &UnitSettings::default());
        self.push(key, label, FieldKind::Quantity { kind, expr: default.into(), value, min: None })
    }

    /// The first selection field becomes active automatically.
    pub fn selection(mut self, key: &str, label: &str, filter: &[SelectKind], max: Option<usize>) -> Self {
        if self.active_selection.is_none() {
            self.active_selection = Some(key.into());
        }
        self.push(key, label, FieldKind::Selection { filter: filter.to_vec(), items: Vec::new(), max })
    }

    pub fn choice(self, key: &str, label: &str, options: &[&str]) -> Self {
        self.push(key, label, FieldKind::Choice { options: options.iter().map(|s| s.to_string()).collect(), selected: 0 })
    }

    pub fn toggle(self, key: &str, label: &str, on: bool) -> Self {
        self.push(key, label, FieldKind::Toggle(on))
    }

    pub fn flip(self, key: &str, label: &str) -> Self {
        self.push(key, label, FieldKind::Flip(false))
    }

    pub fn text(self, key: &str, label: &str, value: &str) -> Self {
        self.push(key, label, FieldKind::Text(value.into()))
    }

    /// Section heading (read-only).
    pub fn heading(self, key: &str, title: &str) -> Self {
        self.push(key, title, FieldKind::Info { text: String::new(), heading: true })
    }

    /// Read-only text line, updated by the dialog's refresh rules.
    pub fn info(self, key: &str, label: &str, text: &str) -> Self {
        self.push(key, label, FieldKind::Info { text: text.into(), heading: false })
    }

    /// Replace the options of a choice field, keeping the selection index in range.
    pub fn set_options(&mut self, key: &str, opts: Vec<String>, selected: usize) {
        if let Some(Field { kind: FieldKind::Choice { options, selected: sel }, .. }) = self.field_mut(key) {
            *sel = selected.min(opts.len().saturating_sub(1));
            *options = opts;
        }
    }

    /// Mark the most recently added field as optional.
    pub fn optional(mut self) -> Self {
        if let Some(f) = self.fields.last_mut() {
            f.optional = true;
        }
        self
    }

    /// Attach a tooltip to the most recently added field.
    pub fn tip(mut self, tip: &str) -> Self {
        if let Some(f) = self.fields.last_mut() {
            f.tooltip = Some(tip.into());
        }
        self
    }

    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut Field> {
        self.fields.iter_mut().find(|f| f.key == key)
    }

    /// Parsed value in internal units (mm / rad).
    pub fn value(&self, key: &str) -> Option<f64> {
        match &self.field(key)?.kind {
            FieldKind::Quantity { value: Ok(v), .. } => Some(*v),
            _ => None,
        }
    }

    pub fn selection_items(&self, key: &str) -> &[SceneRef] {
        match self.field(key).map(|f| &f.kind) {
            Some(FieldKind::Selection { items, .. }) => items,
            _ => &[],
        }
    }

    pub fn choice_index(&self, key: &str) -> Option<usize> {
        match self.field(key)?.kind {
            FieldKind::Choice { selected, .. } => Some(selected),
            _ => None,
        }
    }

    pub fn flag(&self, key: &str) -> Option<bool> {
        match self.field(key)?.kind {
            FieldKind::Toggle(b) | FieldKind::Flip(b) => Some(b),
            _ => None,
        }
    }

    /// Filter of the active selection field (used to restrict viewport picking).
    pub fn active_filter(&self) -> Option<Vec<SelectKind>> {
        let f = self.field(self.active_selection.as_deref()?)?;
        if !f.visible {
            return None;
        }
        match &f.kind {
            FieldKind::Selection { filter, .. } => Some(filter.clone()),
            _ => None,
        }
    }

    /// Ensure `active_selection` points to a visible selection field (or `None`).
    pub fn sync_active_selection(&mut self) {
        let valid = self
            .active_selection
            .as_deref()
            .and_then(|k| self.field(k))
            .is_some_and(|f| f.visible && matches!(f.kind, FieldKind::Selection { .. }));
        if !valid {
            self.active_selection = self
                .fields
                .iter()
                .find(|f| f.visible && matches!(f.kind, FieldKind::Selection { .. }))
                .map(|f| f.key.clone());
        }
    }

    /// Route a viewport click into the active selection field. Returns true if consumed.
    pub fn offer_pick(&mut self, r: SceneRef) -> bool {
        self.sync_active_selection();
        let Some(key) = self.active_selection.clone() else { return false };
        let Some(Field { visible: true, kind: FieldKind::Selection { filter, items, max }, .. }) = self.field_mut(&key) else { return false };
        let ok = filter.contains(&r.kind()) || (r.kind() == SelectKind::Face && filter.contains(&SelectKind::SketchRegion));
        if !ok {
            return false;
        }
        if let Some(i) = items.iter().position(|x| *x == r) {
            items.remove(i);
        } else {
            if max.is_some_and(|m| items.len() >= m) {
                if *max == Some(1) {
                    items.clear();
                } else {
                    return true;
                }
            }
            items.push(r);
        }
        true
    }

    /// Re-evaluate every quantity field with `units` and `self.variables`.
    pub fn reparse_quantities(&mut self, units: &UnitSettings) {
        let vars = self.variables.clone();
        for f in &mut self.fields {
            if let FieldKind::Quantity { kind, expr, value, min } = &mut f.kind {
                *value = super::quantity::parse_quantity_with(expr, *kind, units, &vars).and_then(|v| {
                    if let Some(m) = *min
                        && v < m
                    {
                        Err(format!("Must be at least {m}"))
                    } else {
                        Ok(v)
                    }
                });
            }
        }
    }

    /// True when every quantity parses and every selection field has items.
    pub fn is_valid(&self) -> bool {
        self.fields.iter().filter(|f| f.visible).all(|f| match &f.kind {
            FieldKind::Quantity { value, .. } => value.is_ok(),
            FieldKind::Selection { items, .. } => f.optional || !items.is_empty(),
            _ => true,
        })
    }

    /// Selection references shown highlighted while the dialog is open.
    pub fn all_selected(&self) -> Vec<SceneRef> {
        self.fields.iter().filter(|f| f.visible).flat_map(|f| match &f.kind {
            FieldKind::Selection { items, .. } => items.clone(),
            _ => Vec::new(),
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dlg() -> FeatureDialog {
        FeatureDialog::new("extrude", "Extrude", Icon::Extrude)
            .selection("faces", "Faces", &[SelectKind::Face], None)
            .quantity("depth", "Depth", QuantityKind::Length, "1 in")
            .toggle("merge", "Merge", true)
    }

    #[test]
    fn values_and_validity() {
        let mut d = dlg();
        assert!((d.value("depth").unwrap() - 25.4).abs() < 1e-9);
        assert!(!d.is_valid());
        assert!(d.offer_pick(SceneRef::Face { body: 1, face: 2 }));
        assert!(!d.offer_pick(SceneRef::Plane(1)));
        assert!(d.is_valid());
        assert_eq!(d.flag("merge"), Some(true));
        // clicking again deselects
        d.offer_pick(SceneRef::Face { body: 1, face: 2 });
        assert!(d.selection_items("faces").is_empty());
    }
}
