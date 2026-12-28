//! Bridge between feature parameters and the cad-expr expression engine.

use super::error::{RResult, RegenError};
use crate::document::Document;
use crate::expr::Expr;
use cad_expr::{Dim, DocUnits, EvalContext, Quantity, VariableTable};
use std::collections::BTreeMap;

/// Evaluates feature expressions against the document's variables and units.
pub struct Evaluator {
    units: DocUnits,
    values: BTreeMap<String, Quantity>,
}

impl Evaluator {
    pub fn new(doc: &Document) -> Self {
        let units = DocUnits::new(doc.units.length, doc.units.angle);
        let values = doc.variables.evaluated_values(units);
        Evaluator { units, values }
    }

    fn eval(&self, e: &str, dim: Dim) -> RResult<f64> {
        let ctx = EvalContext::with_vars(self.units, &self.values);
        cad_expr::evaluate(e, &ctx, dim).map_err(|err| RegenError::Expr { expr: e.to_string(), msg: err.to_string() })
    }

    /// Evaluate a length (result in mm).
    pub fn length(&self, e: &Expr) -> RResult<f64> {
        self.eval(e.as_str(), Dim::LENGTH)
    }
    /// Evaluate an angle (result in radians).
    pub fn angle(&self, e: &Expr) -> RResult<f64> {
        self.eval(e.as_str(), Dim::ANGLE)
    }
    /// Evaluate a unitless number.
    pub fn number(&self, e: &Expr) -> RResult<f64> {
        self.eval(e.as_str(), Dim::UNITLESS)
    }
    /// Evaluate a positive integer count.
    pub fn count(&self, e: &Expr) -> RResult<usize> {
        let v = self.number(e)?.round();
        if !(1.0..=10000.0).contains(&v) {
            return Err(RegenError::Invalid(format!("count must be between 1 and 10000 (got {v})")));
        }
        Ok(v as usize)
    }

    /// Evaluate every dimensional constraint's expression in a sketch and
    /// store the resulting internal value.
    pub fn apply_sketch_dimensions(&self, sketch: &mut cad_sketch::Sketch) -> RResult<()> {
        let mut first_err = None;
        sketch.for_each_dimension_mut(|expr: &str, is_angle: bool, value: &mut f64| {
            let r = if is_angle { self.eval(expr, Dim::ANGLE) } else { self.eval(expr, Dim::LENGTH) };
            match r {
                Ok(v) => *value = v,
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        });
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Create or update a variable in a table (validating the expression).
    pub fn set_variable(table: &mut VariableTable, name: &str, expr: &str) -> Result<(), String> {
        table.set(name, expr).map_err(|e| e.to_string())
    }

    /// Create or update a variable in a table using explicit document units.
    pub fn set_variable_with_units(table: &mut VariableTable, name: &str, expr: &str, units: DocUnits) -> Result<(), String> {
        table.set_with_units(name, expr, units).map_err(|e| e.to_string())
    }
}
