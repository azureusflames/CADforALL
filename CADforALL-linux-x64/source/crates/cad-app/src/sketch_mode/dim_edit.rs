//! Typing dimension values / expressions (inline field + properties pane).

use super::api::SketchEvent;
use super::dim_value::{parse_dim, ParsedValue};
use super::editor::SketchEditor;
use super::overlay::dims::default_label;
use cad_core::DVec2;

#[derive(Clone, Debug, PartialEq)]
pub struct DimEdit {
    pub constraint: u64,
    pub text: String,
    /// The first typed character replaces the whole text.
    pub fresh: bool,
    pub error: Option<String>,
}

impl SketchEditor {
    /// Text position of dimension `c` (stored label or automatic).
    pub(super) fn dim_label(&self, c: u64) -> Option<DVec2> {
        let con = self.sketch.constraints.get(&c)?;
        con.dimension.as_ref()?.label.or_else(|| default_label(&self.sketch, &con.kind, self.pixel_size))
    }

    /// Start typing a value for dimension `c`.
    pub(super) fn start_edit(&mut self, c: u64) -> Vec<SketchEvent> {
        let Some(d) = self.sketch.constraints.get(&c).and_then(|c| c.dimension.as_ref()) else { return vec![] };
        if d.driven {
            return vec![self.set_status("Driven (reference) dimensions cannot be edited; make it driving first".into())];
        }
        self.edit = Some(DimEdit { constraint: c, text: d.expr.clone(), fresh: true, error: None });
        let mut ev = vec![SketchEvent::RequestDimensionEdit { constraint: c }];
        ev.extend(self.refresh_status());
        ev
    }

    /// Feed typed characters to the inline field.
    pub(super) fn type_keys(&mut self, keys: &str) -> Vec<SketchEvent> {
        let mut ev = vec![];
        for ch in keys.chars() {
            let Some(e) = self.edit.as_mut() else { break };
            match ch {
                '\n' | '\r' => ev.extend(self.commit_edit()),
                '\u{1b}' => self.edit = None,
                '\u{8}' => {
                    if e.fresh {
                        e.text.clear();
                    } else {
                        e.text.pop();
                    }
                    e.fresh = false;
                }
                c if !c.is_control() => {
                    if e.fresh {
                        e.text.clear();
                    }
                    e.fresh = false;
                    e.text.push(c);
                }
                _ => {}
            }
        }
        ev
    }

    /// Apply the typed text; keeps the field open on parse errors.
    pub(super) fn commit_edit(&mut self) -> Vec<SketchEvent> {
        let Some(e) = self.edit.clone() else { return vec![] };
        match self.set_dimension_expr(e.constraint, &e.text) {
            Ok(ev) => {
                self.edit = None;
                let mut ev = ev;
                ev.extend(self.refresh_status());
                ev
            }
            Err(msg) => {
                if let Some(ed) = self.edit.as_mut() {
                    ed.error = Some(msg.clone());
                }
                vec![self.set_status(format!("Invalid value: {msg}"))]
            }
        }
    }

    /// Set a dimension's expression (constant expressions are evaluated
    /// immediately; ones with unknown variables are kept for regeneration).
    pub fn set_dimension_expr(&mut self, c: u64, text: &str) -> Result<Vec<SketchEvent>, String> {
        let kind = self.sketch.constraints.get(&c).ok_or("no such dimension")?.kind.clone();
        let parsed = parse_dim(text, &kind, &self.units, &self.vars)?;
        let text = text.trim().to_string();
        let mut ev = self.edit_sketch(|sk| {
            let Some(d) = sk.constraints.get_mut(&c).and_then(|c| c.dimension.as_mut()) else { return false };
            d.expr = text;
            if let ParsedValue::Value(v) = parsed {
                d.value = v;
            }
            true
        });
        if parsed == ParsedValue::Deferred {
            ev.push(self.set_status("Expression uses variables: it is evaluated when the model regenerates".into()));
        }
        Ok(ev)
    }

    /// Toggle driving / driven (reference) for dimension `c`.
    pub fn toggle_driven(&mut self, c: u64) -> Vec<SketchEvent> {
        let units = self.units.clone();
        self.edit_sketch(|sk| {
            let Some(con) = sk.constraints.get_mut(&c) else { return false };
            let kind = con.kind.clone();
            let Some(d) = con.dimension.as_mut() else { return false };
            d.driven = !d.driven;
            if !d.driven {
                d.expr = super::dim_value::initial_expr(&kind, d.value, &units);
            }
            true
        })
    }
}
