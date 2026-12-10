//! Variable commands (`#name` values usable in every expression).

use super::Ctx;
use crate::protocol::command::{NameArg, SetVariable};
use crate::protocol::{CmdError, CmdResult};
use cad_expr::{format_quantity, DocUnits};
use serde_json::{json, Value};

impl Ctx<'_> {
    pub fn variables_json(&self) -> Vec<Value> {
        let doc = &self.session.doc;
        let units = DocUnits::new(doc.units.length, doc.units.angle);
        let values = doc.variables.evaluated_values(units);
        doc.variables
            .iter()
            .map(|v| {
                let mut o = json!({"name": v.name(), "expression": v.expression()});
                match values.get(v.name()) {
                    Some(q) => o["value"] = json!(format_quantity(*q, units, 6)),
                    None => o["error"] = json!("does not evaluate"),
                }
                o
            })
            .collect()
    }

    pub fn set_variable(&mut self, a: SetVariable) -> CmdResult<Value> {
        let name = a.name.trim().trim_start_matches('#').to_string();
        let expr = a.value.expr();
        self.session.set_variable(&name, &expr).map_err(|e| {
            CmdError::invalid(format!("cannot set #{name}: {e}"))
                .with_hint("names start with a letter (letters, digits, _); values are expressions like \"25 mm\" or \"#width * 2\"")
        })?;
        Ok(json!({"variables": self.variables_json()}))
    }

    pub fn list_variables(&mut self) -> CmdResult<Value> {
        Ok(json!({"variables": self.variables_json()}))
    }

    pub fn delete_variable(&mut self, a: NameArg) -> CmdResult<Value> {
        let name = a.name.trim().trim_start_matches('#').to_string();
        if !self.session.doc.variables.contains(&name) {
            return Err(CmdError::not_found(format!("no variable #{name}")));
        }
        let mut probe = self.session.doc.variables.clone();
        probe.remove(&name).map_err(|e| CmdError::invalid(format!("cannot delete #{name}: {e}")).with_hint("change the variables that use it first"))?;
        self.session.edit("Delete variable", |d| d.variables = probe);
        Ok(json!({"deleted": name, "variables": self.variables_json()}))
    }
}
