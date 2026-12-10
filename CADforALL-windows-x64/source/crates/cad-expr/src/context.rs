//! Evaluation context: document default units and variable lookup.

use crate::dimension::Quantity;
use cad_core::{AngleUnit, LengthUnit};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The document's default display/input units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct DocUnits {
    pub length: LengthUnit,
    pub angle: AngleUnit,
}

impl DocUnits {
    pub const fn new(length: LengthUnit, angle: AngleUnit) -> Self {
        DocUnits { length, angle }
    }
}

/// Resolves variable names (without a leading `#`) to quantities.
pub trait VariableLookup {
    fn lookup(&self, name: &str) -> Option<Quantity>;
}

/// A lookup with no variables.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoVariables;

impl VariableLookup for NoVariables {
    fn lookup(&self, _: &str) -> Option<Quantity> {
        None
    }
}

impl VariableLookup for HashMap<String, Quantity> {
    fn lookup(&self, name: &str) -> Option<Quantity> {
        self.get(name).copied()
    }
}

impl VariableLookup for BTreeMap<String, Quantity> {
    fn lookup(&self, name: &str) -> Option<Quantity> {
        self.get(name).copied()
    }
}

impl<F: Fn(&str) -> Option<Quantity>> VariableLookup for F {
    fn lookup(&self, name: &str) -> Option<Quantity> {
        self(name)
    }
}

/// Everything an evaluation needs besides the expression itself.
#[derive(Clone, Copy)]
pub struct EvalContext<'a> {
    pub units: DocUnits,
    pub vars: &'a dyn VariableLookup,
}

impl<'a> EvalContext<'a> {
    /// Context with the given units and no variables.
    pub fn new(units: DocUnits) -> EvalContext<'static> {
        EvalContext { units, vars: &NoVariables }
    }
    pub fn with_vars(units: DocUnits, vars: &'a dyn VariableLookup) -> Self {
        EvalContext { units, vars }
    }
}

impl Default for EvalContext<'static> {
    fn default() -> Self {
        EvalContext::new(DocUnits::default())
    }
}
