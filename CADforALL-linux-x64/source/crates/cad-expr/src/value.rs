//! Internal evaluation value: a quantity plus a "bare number" flag.
//!
//! A value is *bare* when it came only from unit-less literals/constants
//! (e.g. `5` or `2*pi`). Bare values adopt the document's default unit when
//! combined additively with a dimensioned value (`10mm + 5`) or when the
//! caller expects a dimension.

use crate::context::DocUnits;
use crate::dimension::{Dim, Quantity};
use crate::error::{ErrorKind, ExprError, Span};
use crate::units::default_factor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Value {
    pub value: f64,
    pub dim: Dim,
    pub bare: bool,
}

impl Value {
    pub fn bare(value: f64) -> Self {
        Value { value, dim: Dim::UNITLESS, bare: true }
    }
    pub fn new(value: f64, dim: Dim) -> Self {
        Value { value, dim, bare: false }
    }
    pub fn with(self, value: f64) -> Self {
        Value { value, ..self }
    }
    pub fn boolean(b: bool) -> Self {
        Value::bare(if b { 1.0 } else { 0.0 })
    }
    pub fn truthy(self) -> bool {
        self.value != 0.0
    }
    pub fn quantity(self) -> Quantity {
        Quantity::new(self.value, self.dim)
    }

    /// Convert a bare value into `dim` using the default units.
    fn adopt(self, dim: Dim, units: DocUnits) -> Self {
        Value::new(self.value * default_factor(dim, units), dim)
    }
}

/// Bring all values to a common dimension, converting bare numbers to the
/// dimension of the first non-bare value. Errors if dimensions disagree.
pub(crate) fn unify(vals: &mut [Value], units: DocUnits, op: &str, span: Span) -> Result<Dim, ExprError> {
    let Some(target) = vals.iter().find(|v| !v.bare).map(|v| v.dim) else {
        return Ok(Dim::UNITLESS);
    };
    for v in vals.iter_mut() {
        if v.bare && !target.is_unitless() {
            *v = v.adopt(target, units);
            if !v.value.is_finite() {
                return Err(ExprError::new(ErrorKind::NotFinite, span));
            }
        } else if v.dim != target {
            let kind = ErrorKind::IncompatibleDims { op: op.into(), left: target, right: v.dim };
            return Err(ExprError::new(kind, span));
        }
    }
    Ok(target)
}

/// True if every value is bare.
pub(crate) fn all_bare(vals: &[Value]) -> bool {
    vals.iter().all(|v| v.bare)
}

/// Convert the final value to `expected`, applying default units to bare numbers.
pub(crate) fn coerce(v: Value, expected: Dim, units: DocUnits, span: Span) -> Result<f64, ExprError> {
    if v.dim == expected {
        Ok(v.value)
    } else if v.bare {
        Ok(v.adopt(expected, units).value)
    } else {
        Err(ExprError::new(ErrorKind::WrongResultDim { expected, found: v.dim }, span))
    }
}

/// `base ^ exp` with dimension checking.
pub(crate) fn power(base: Value, exp: Value, span: Span) -> Result<Value, ExprError> {
    if !exp.dim.is_unitless() {
        let kind = ErrorKind::BadArgument { func: "pow".into(), expected: "a unitless exponent".into(), found: exp.dim };
        return Err(ExprError::new(kind, span));
    }
    let dim = base.dim.pow(exp.value).ok_or_else(|| {
        let msg = format!("cannot raise {} to the power {}: the resulting unit is not whole", base.dim, exp.value);
        ExprError::new(ErrorKind::Domain(msg), span)
    })?;
    let value = base.value.powf(exp.value);
    Ok(Value { value, dim, bare: base.bare && exp.bare })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{AngleUnit, LengthUnit};

    #[test]
    fn unify_bare_adopts_unit() {
        let u = DocUnits::new(LengthUnit::Inch, AngleUnit::Degree);
        let mut v = [Value::new(10.0, Dim::LENGTH), Value::bare(2.0)];
        assert_eq!(unify(&mut v, u, "add", Span::default()).unwrap(), Dim::LENGTH);
        assert_eq!(v[1].value, 50.8);
        assert!(!v[1].bare);
    }

    #[test]
    fn unify_mismatch_and_overflow() {
        let mut v = [Value::new(1.0, Dim::LENGTH), Value::new(1.0, Dim::ANGLE)];
        assert!(unify(&mut v, DocUnits::default(), "add", Span::default()).is_err());
        let mut v = [Value::new(1.0, Dim::LENGTH), Value::new(1.0, Dim::UNITLESS)];
        assert!(unify(&mut v, DocUnits::default(), "add", Span::default()).is_err());
        let u = DocUnits::new(LengthUnit::Meter, AngleUnit::Degree);
        let mut v = [Value::new(1000.0, Dim::LENGTH), Value::bare(1e306)];
        assert!(matches!(unify(&mut v, u, "eq", Span::default()), Err(e) if e.kind == ErrorKind::NotFinite));
    }
}
