//! Ordered table of named variables with dependency tracking.

mod graph;
mod rename;

use crate::ast::Constant;
use crate::context::{DocUnits, EvalContext, VariableLookup};
use crate::dimension::{Dim, Quantity};
use crate::error::{ErrorKind, ExprError, Span, TableError};
use crate::eval::{eval_expr, eval_expr_quantity};
use crate::parser::parse;
use crate::units::is_unit_name;
use graph::{Deps, cycle_containing, find_cycle_from, topo_order};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// Names of variables referenced by `expr` (without `#`), in first-use order.
pub fn referenced_variables(expr: &str) -> Result<Vec<String>, ExprError> {
    Ok(parse(expr)?.variables())
}

#[derive(Clone, Debug, Default)]
struct RefCache(OnceLock<Vec<String>>);

impl PartialEq for RefCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl RefCache {
    fn with(refs: Vec<String>) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(refs);
        Self(cell)
    }

    fn get<'a>(&'a self, expr: &str) -> &'a [String] {
        self.0.get_or_init(|| referenced_variables(expr).unwrap_or_default())
    }
}

/// One named variable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    name: String,
    expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// If set, the variable has this dimension and bare numbers take default units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dim: Option<Dim>,
    /// Cached result of the last [`VariableTable::evaluate_all`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<Quantity>,
    #[serde(skip)]
    error: Option<ExprError>,
    #[serde(skip)]
    refs: RefCache,
}

impl Variable {
    pub fn name(&self) -> &str { &self.name }
    pub fn expression(&self) -> &str { &self.expression }
    pub fn description(&self) -> Option<&str> { self.description.as_deref() }
    /// Declared dimension, if any.
    pub fn declared_dim(&self) -> Option<Dim> { self.dim }
    /// Cached value from the last evaluation.
    pub fn value(&self) -> Option<Quantity> { self.value }
    /// Error from the last evaluation.
    pub fn error(&self) -> Option<&ExprError> { self.error.as_ref() }
}

/// Ordered collection of variables.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VariableTable {
    vars: Vec<Variable>,
}

fn normalize(name: &str) -> &str {
    let s = name.trim();
    s.strip_prefix('#').unwrap_or(s).trim()
}

fn validate_name(name: &str) -> Result<(), TableError> {
    let bad = |reason: &str| Err(TableError::InvalidName { name: name.into(), reason: reason.into() });
    let mut chars = name.chars();
    match chars.next() {
        None => return bad("it is empty"),
        Some(c) if !(c == '_' || c.is_alphabetic()) => return bad("it must start with a letter or '_'"),
        _ => {}
    }
    if !chars.all(|c| c == '_' || c.is_alphanumeric()) {
        return bad("only letters, digits and '_' are allowed");
    }
    if Constant::from_name(name).is_some() {
        return bad("it is a built-in constant");
    }
    if is_unit_name(name) {
        return bad("it is a unit name");
    }
    Ok(())
}

impl VariableTable {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.vars.len() }
    pub fn is_empty(&self) -> bool { self.vars.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = &Variable> { self.vars.iter() }
    pub fn names(&self) -> Vec<String> { self.vars.iter().map(|v| v.name.clone()).collect() }
    fn index(&self, name: &str) -> Option<usize> {
        let n = normalize(name);
        self.vars.iter().position(|v| v.name == n)
    }
    fn index_or_err(&self, name: &str) -> Result<usize, TableError> {
        self.index(name).ok_or_else(|| TableError::NotFound(normalize(name).into()))
    }
    /// Look up a variable (a leading `#` is ignored).
    pub fn get(&self, name: &str) -> Option<&Variable> { self.index(name).map(|i| &self.vars[i]) }
    pub fn contains(&self, name: &str) -> bool { self.index(name).is_some() }
    /// Cached value of a variable.
    pub fn value(&self, name: &str) -> Option<Quantity> { self.get(name).and_then(|v| v.value) }

    /// Add a variable whose dimension is inferred from its expression.
    pub fn add(&mut self, name: &str, expression: &str, description: Option<&str>) -> Result<(), TableError> {
        self.insert(name, expression, description, None)
    }

    /// Add a variable with a declared dimension (bare numbers take default units).
    pub fn add_with_dim(&mut self, name: &str, expression: &str, dim: Dim, description: Option<&str>) -> Result<(), TableError> {
        self.insert(name, expression, description, Some(dim))
    }

    fn insert(&mut self, name: &str, expression: &str, description: Option<&str>, dim: Option<Dim>) -> Result<(), TableError> {
        let name = normalize(name);
        validate_name(name)?;
        if self.contains(name) {
            return Err(TableError::Duplicate(name.into()));
        }
        let refs = referenced_variables(expression)?;
        self.check_cycle(name, refs.clone())?;
        self.vars.push(Variable {
            name: name.into(),
            expression: expression.into(),
            description: description.map(Into::into),
            dim,
            value: None,
            error: None,
            refs: RefCache::with(refs),
        });
        Ok(())
    }

    /// Change a variable's expression (rejects parse errors and cycles).
    pub fn set_expression(&mut self, name: &str, expression: &str) -> Result<(), TableError> {
        let i = self.index_or_err(name)?;
        let refs = referenced_variables(expression)?;
        self.check_cycle(&self.vars[i].name.clone(), refs.clone())?;
        self.vars[i].expression = expression.into();
        self.vars[i].refs = RefCache::with(refs);
        Ok(())
    }

    pub fn set_description(&mut self, name: &str, description: Option<&str>) -> Result<(), TableError> {
        let i = self.index_or_err(name)?;
        self.vars[i].description = description.map(Into::into);
        Ok(())
    }

    pub fn set_dim(&mut self, name: &str, dim: Option<Dim>) -> Result<(), TableError> {
        let i = self.index_or_err(name)?;
        self.vars[i].dim = dim;
        Ok(())
    }

    /// Move a variable to position `index` (clamped).
    pub fn move_to(&mut self, name: &str, index: usize) -> Result<(), TableError> {
        let i = self.index_or_err(name)?;
        let v = self.vars.remove(i);
        self.vars.insert(index.min(self.vars.len()), v);
        Ok(())
    }

    /// Variables that `name` directly references (only those in the table).
    pub fn dependencies(&self, name: &str) -> Vec<String> {
        self.deps().remove(normalize(name)).unwrap_or_default()
    }

    /// Variables whose expressions directly reference `name`.
    pub fn dependents(&self, name: &str) -> Vec<String> {
        let n = normalize(name);
        let deps = self.deps();
        self.vars
            .iter()
            .filter(|v| deps.get(&v.name).is_some_and(|d| d.iter().any(|x| x == n)))
            .map(|v| v.name.clone())
            .collect()
    }

    /// Remove a variable; fails with [`TableError::InUse`] if referenced.
    pub fn remove(&mut self, name: &str) -> Result<Variable, TableError> {
        let i = self.index_or_err(name)?;
        let users = self.dependents(name);
        if !users.is_empty() {
            return Err(TableError::InUse { name: self.vars[i].name.clone(), users });
        }
        Ok(self.vars.remove(i))
    }

    /// Remove a variable even if referenced (its users will fail to evaluate).
    pub fn force_remove(&mut self, name: &str) -> Result<Variable, TableError> {
        let i = self.index_or_err(name)?;
        Ok(self.vars.remove(i))
    }

    /// Rename a variable and update every reference to it.
    /// Returns the names of variables whose expressions were rewritten.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<Vec<String>, TableError> {
        let i = self.index_or_err(old)?;
        let (old, new) = (self.vars[i].name.clone(), normalize(new).to_string());
        if old == new {
            return Ok(Vec::new());
        }
        validate_name(&new)?;
        if self.contains(&new) {
            return Err(TableError::Duplicate(new));
        }
        let mut next = self.clone();
        let mut changed = Vec::new();
        for v in &mut next.vars {
            if let Some(e) = rename::rename_in(&v.expression, &old, &new) {
                v.expression = e;
                v.refs = RefCache::default();
                changed.push(v.name.clone());
            }
        }
        next.vars[i].name = new.clone();
        if let Some(c) = cycle_containing(&next.deps(), &new) {
            return Err(TableError::Cycle(c));
        }
        for c in &mut changed {
            if *c == old {
                c.clone_from(&new);
            }
        }
        *self = next;
        Ok(changed)
    }

    /// Dependency map over table members (unknown references are ignored).
    fn deps(&self) -> Deps {
        self.deps_with(None)
    }

    fn deps_with(&self, pending: Option<&str>) -> Deps {
        self.vars
            .iter()
            .map(|v| {
                let known = v
                    .refs
                    .get(&v.expression)
                    .iter()
                    .filter(|r| self.contains(r) || pending == Some(r.as_str()))
                    .cloned()
                    .collect();
                (v.name.clone(), known)
            })
            .collect()
    }

    fn check_cycle(&self, name: &str, refs: Vec<String>) -> Result<(), TableError> {
        let mut deps = self.deps_with(Some(name));
        let known = refs.into_iter().filter(|r| r == name || self.contains(r)).collect();
        deps.insert(name.into(), known);
        if let Some(c) = cycle_containing(&deps, name) {
            return Err(TableError::Cycle(c));
        }
        Ok(())
    }

    /// Names in a valid evaluation order, or the first cycle found.
    pub fn evaluation_order(&self) -> Result<Vec<String>, TableError> {
        let deps = self.deps();
        let (sorted, blocked) = topo_order(&self.names(), &deps);
        match blocked.first() {
            None => Ok(sorted),
            Some(b) => {
                let cyc = blocked.iter().find_map(|n| cycle_containing(&deps, n)).or_else(|| find_cycle_from(&deps, b)).unwrap_or_default();
                Err(TableError::Cycle(cyc))
            }
        }
    }

    /// Evaluate every variable without touching the cache.
    fn compute(&self, units: DocUnits) -> HashMap<String, Result<Quantity, ExprError>> {
        let deps = self.deps();
        let (sorted, blocked) = topo_order(&self.names(), &deps);
        let mut results: HashMap<String, Result<Quantity, ExprError>> = HashMap::new();
        for name in &sorted {
            let r = self.evaluate_one(name, &deps, &results, units);
            results.insert(name.clone(), r);
        }
        for name in &blocked {
            let kind = if let Some(cyc) = cycle_containing(&deps, name) {
                ErrorKind::Cycle(cyc)
            } else {
                ErrorKind::DependencyError(deps[name].iter().find(|d| blocked.contains(d)).cloned().unwrap_or_default())
            };
            let span = Span::new(0, self.get(name).map_or(0, |v| v.expression.len()));
            results.insert(name.clone(), Err(ExprError::new(kind, span)));
        }
        results
    }

    /// Evaluate every variable in dependency order, caching values.
    /// Returns the per-variable errors (empty when all succeeded), in table order.
    pub fn evaluate_all(&mut self, units: DocUnits) -> Vec<(String, ExprError)> {
        let mut results = self.compute(units);
        let mut errors = Vec::new();
        for v in &mut self.vars {
            match results.remove(&v.name) {
                Some(Ok(q)) => (v.value, v.error) = (Some(q), None),
                Some(Err(e)) => {
                    errors.push((v.name.clone(), e.clone()));
                    (v.value, v.error) = (None, Some(e));
                }
                None => {}
            }
        }
        errors
    }

    /// All successfully evaluated variables (keys without `#`); does not modify the cache.
    pub fn evaluated_values(&self, units: DocUnits) -> BTreeMap<String, Quantity> {
        self.compute(units).into_iter().filter_map(|(k, r)| r.ok().map(|q| (k, q))).collect()
    }

    /// Create or update a variable (name with or without `#`). Validates the name,
    /// syntax, cycles, and that the expression evaluates (unknown variables,
    /// dimension errors, ...) with default units. Errors caused only by another
    /// broken variable are tolerated. On error the table is unchanged.
    pub fn set(&mut self, name: &str, expr: &str) -> Result<(), TableError> {
        self.set_with_units(name, expr, DocUnits::default())
    }

    /// Like [`VariableTable::set`], evaluating against explicit document `units`.
    pub fn set_with_units(&mut self, name: &str, expr: &str, units: DocUnits) -> Result<(), TableError> {
        let mut next = self.clone();
        let key = normalize(name);
        if next.contains(key) {
            next.set_expression(key, expr)?;
        } else {
            next.add(key, expr, None)?;
        }
        if let Some(Err(e)) = next.compute(units).remove(key)
            && !matches!(e.kind, ErrorKind::DependencyError(_))
        {
            return Err(TableError::Expr(e));
        }
        *self = next;
        Ok(())
    }

    fn evaluate_one(
        &self,
        name: &str,
        deps: &Deps,
        results: &HashMap<String, Result<Quantity, ExprError>>,
        units: DocUnits,
    ) -> Result<Quantity, ExprError> {
        let var = self.get(name).expect("name from table");
        let expr = parse(&var.expression)?;
        if let Some(bad) = deps[name].iter().find(|d| !matches!(results.get(*d), Some(Ok(_)))) {
            return Err(ExprError::new(ErrorKind::DependencyError(bad.clone()), expr.span));
        }
        let lookup = |n: &str| results.get(n).and_then(|r| r.as_ref().ok()).copied();
        let ctx = EvalContext::with_vars(units, &lookup);
        match var.dim {
            Some(d) => Ok(Quantity::new(eval_expr(&expr, &ctx, d)?, d)),
            None => eval_expr_quantity(&expr, &ctx),
        }
    }
}

impl VariableLookup for VariableTable {
    fn lookup(&self, name: &str) -> Option<Quantity> {
        self.value(name)
    }
}
